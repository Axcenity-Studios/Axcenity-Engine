//! Checkpoints without a script (the obstacle course walk, 2026-12-31: a
//! Checkpoint did nothing until a script made it active, and a fall lost
//! the game).
//!
//! A `Checkpoint` inside a part makes the part a checkpoint pad (Insert >
//! Checkpoint makes one). The **server** (`step_server`, from
//! `character_system::step_health`) sets a player's `Checkpoint` to it
//! once their character stands on the pad or walks through it, so each
//! player has their own: their next character starts there
//! (`Player:LoadCharacter`). A character that fell off the world comes
//! back at once, at its player's checkpoint or else on a SpawnPoint,
//! unless the fall lost them the game (`game_result`, `LoseWhen`).
//!
//! Each **device** shows its own player's checkpoint (`step`): that pad
//! turns the Checkpoint's `ReachedColor`, and every other pad keeps the
//! color it had when the device first saw it, even when the server's own
//! device colored it for its player.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use axcenity_core::{ClassName, Color3, InstanceId, Value, Vector3, World};
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{ScriptRuntime, Side, lent_world_mut as world_mut};
use mlua::Lua;

use crate::pickups::{characters, players};

/// How far over a pad's top a character's feet may be and still be on
/// it, in units: a little hop still counts.
const ABOVE: f32 = 1.5;

/// How far under a pad's bottom feet may be: a pad sunk into the ground,
/// or walked through, still counts.
const BELOW: f32 = 0.5;

/// Reaches checkpoints on the server and shows each device's own: see the
/// module documentation. One per runtime; [`crate::install`] adds it.
#[derive(Default)]
pub struct CheckpointSystem {
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// This device: each pad's color as it first saw it.
    colors: HashMap<InstanceId, Color3>,
}

fn vector(world: &World, id: InstanceId, name: &str) -> Option<Vector3> {
    world.get(id)?.property(name)?.as_vector3()
}

fn color(world: &World, id: InstanceId, name: &str) -> Option<Color3> {
    match world.get(id)?.property(name)? {
        Value::Color3(color) => Some(*color),
        _ => None,
    }
}

/// The Checkpoint a player reached last, while it's still in the world.
pub fn checkpoint_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    world
        .get(player)?
        .property("Checkpoint")?
        .as_instance()
        .filter(|&id| world.contains(id))
}

/// Every Checkpoint in the Workspace inside a part, with its part (the
/// pad).
pub fn pads(world: &World) -> Vec<(InstanceId, InstanceId)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Checkpoint)
        .into_iter()
        .filter_map(|checkpoint| {
            let pad = world.get(checkpoint)?.parent()?;
            world
                .get(pad)?
                .class()
                .is_base_part()
                .then_some((checkpoint, pad))
        })
        .collect()
}

/// The middle of the bottom of `character`'s body, if it has parts.
fn feet(world: &World, character: InstanceId) -> Option<Vector3> {
    let mut low = f32::INFINITY;
    let (mut x, mut z, mut count) = (0.0, 0.0, 0.0);
    for part in axcenity_character::body_parts(world, character) {
        let (Some(at), Some(size)) = (vector(world, part, "Position"), vector(world, part, "Size"))
        else {
            continue;
        };
        low = low.min(at.y - size.y.abs() / 2.0);
        x += at.x;
        z += at.z;
        count += 1.0;
    }
    (count > 0.0 && low.is_finite()).then(|| Vector3::new(x / count, low, z / count))
}

/// Whether `feet` are on the pad `pad`: over its top (turned as the pad
/// is, about the vertical), from [`BELOW`] its bottom to [`ABOVE`] its top.
fn on_pad(world: &World, pad: InstanceId, feet: Vector3) -> bool {
    let (Some(at), Some(size)) = (vector(world, pad, "Position"), vector(world, pad, "Size"))
    else {
        return false;
    };
    let yaw = vector(world, pad, "Orientation").map_or(0.0, |o| o.y.to_radians());
    let (sin, cos) = yaw.sin_cos();
    let (dx, dz) = (feet.x - at.x, feet.z - at.z);
    // Into the pad's own axes: turned back by its yaw.
    let (across, along) = (cos * dx - sin * dz, sin * dx + cos * dz);
    let half = Vector3::new(size.x.abs() / 2.0, size.y.abs() / 2.0, size.z.abs() / 2.0);
    across.abs() <= half.x
        && along.abs() <= half.z
        && feet.y >= at.y - half.y - BELOW
        && feet.y <= at.y + half.y + ABOVE
}

/// Whether `character` still has health (or has no Health at all).
fn alive(world: &World, character: InstanceId) -> bool {
    world
        .get(character)
        .map(|c| c.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&child| {
            world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::Health)
        })
        .all(|health| {
            world
                .get(health)
                .and_then(|h| h.property("Health"))
                .and_then(Value::as_number)
                .is_none_or(|left| left > 0.0)
        })
}

/// One server frame, after `game_result`: each player standing on a pad
/// reaches its checkpoint, and each player whose character fell (`falls`,
/// the Models from `Healths::take_falls`) and didn't lose by it comes back
/// at once.
pub fn step_server(runtime: &mut ScriptRuntime, world: &mut World, falls: &[InstanceId]) {
    let pads = pads(world);
    if !pads.is_empty() {
        for (character, player) in characters(world, &players(world)) {
            if !alive(world, character) {
                continue;
            }
            let Some(feet) = feet(world, character) else {
                continue;
            };
            let reached = pads
                .iter()
                .find(|&&(_, pad)| on_pad(world, pad, feet))
                .map(|&(checkpoint, _)| checkpoint);
            if let Some(checkpoint) = reached
                && checkpoint_of(world, player) != Some(checkpoint)
            {
                let _ = world.set_property(player, "Checkpoint", Value::Instance(Some(checkpoint)));
            }
        }
    }
    for &model in falls {
        let Some(player) = system::player_of(world, model) else {
            continue;
        };
        if crate::game_result::has_lost(runtime, player) {
            continue;
        }
        crate::game_result::load_character(runtime, world, player);
    }
}

impl GameSystem for CheckpointSystem {
    /// On each device: its own player's pad turns its `ReachedColor`, the
    /// rest keep their own color.
    fn step(&self, lua: &Lua) {
        if system::side(lua) != Side::Client {
            return;
        }
        let player = system::local_player(lua);
        let Ok(mut world) = world_mut(lua) else {
            return;
        };
        let pads = pads(&world);
        if pads.is_empty() {
            return;
        }
        let mine = player.and_then(|player| checkpoint_of(&world, player));
        let mut state = self.state.borrow_mut();
        state.colors.retain(|&pad, _| world.contains(pad));
        for (checkpoint, pad) in pads {
            let Some(now) = color(&world, pad, "Color") else {
                continue;
            };
            let own = *state.colors.entry(pad).or_insert(now);
            let wanted = if mine == Some(checkpoint) {
                color(&world, checkpoint, "ReachedColor").unwrap_or(own)
            } else {
                own
            };
            if now != wanted {
                let _ = world.set_property(pad, "Color", Value::Color3(wanted));
            }
        }
    }
}
