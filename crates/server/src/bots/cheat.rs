//! `--cheat <kind>`: bots whose device is modified to move its character
//! where the game wouldn't (multiplayer readiness MP3b), to check that the
//! server holds them back, flags them and kicks them while the other
//! players play on. Each gives its character's controller a custom
//! `Movement` on its own device, so nothing there stops it, and moves the
//! character's parts itself.
//!
//! - `speed`: runs back and forth along X at twice `WalkSpeed`, a
//!   quarter second each way, so it stays on the map.
//! - `noclip`: sinks through the floor at `WalkSpeed`. Falling is never
//!   too fast, so only the wall check catches it.
//! - `fly`: rises at 24 units a second (slower than a jump's launch) to
//!   30 units over where it started, and hovers there.
//! - `teleport`: jumps 40 units along X (further than Shield's Standard
//!   teleport distance, 30) ten times a second, back and forth (Shield
//!   Phase 2a).
//! - `seat`: stands still and, every other half second, claims the seat
//!   in the Workspace furthest from it (sets its `Occupant` to its own
//!   controller on its device), to take a car across the map (EA07-4).
//! - `forge`: walks like an honest bot, but four times a second fires
//!   every NetworkEvent in SharedStorage with a million and the first Tool
//!   it holds, as a modified client trying "collect 1000000" and "copy
//!   this" on a game whose Scripts believe it (Shield Phase 2c).
//! - `rejoin`: forges as `forge` does, but leaves and joins again (the
//!   same key, the same UserId) every 2 seconds, before 5 flags can add
//!   up, as a modified client trying to start its count again (Shield
//!   Phase 4).

use anyhow::{Result, bail};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cheat {
    Speed,
    Noclip,
    Fly,
    Seat,
    Teleport,
    Forge,
    Rejoin,
    /// Runs an edited copy of the game: its device sends another content
    /// hash, and otherwise plays honestly (Shield Phase 7).
    Content,
}

impl Cheat {
    pub fn parse(text: &str) -> Result<Cheat> {
        Ok(match text {
            "speed" => Cheat::Speed,
            "noclip" => Cheat::Noclip,
            "fly" => Cheat::Fly,
            "seat" => Cheat::Seat,
            "teleport" => Cheat::Teleport,
            "forge" => Cheat::Forge,
            "rejoin" => Cheat::Rejoin,
            "content" => Cheat::Content,
            _ => bail!(
                "--cheat takes speed, noclip, fly, seat, teleport, forge, rejoin or content, not `{text}`"
            ),
        })
    }

    /// Whether this cheat moves the character (the others fire events).
    pub fn moves(self) -> bool {
        !self.forges()
    }

    /// Whether this cheat fires the game's NetworkEvents with forged
    /// values.
    pub fn forges(self) -> bool {
        matches!(self, Cheat::Forge | Cheat::Rejoin)
    }

    /// How long a rejoining cheat stays before leaving and joining again.
    pub const REJOIN_EVERY: f64 = 2.0;

    /// Moves `character` (its root at `root`, having started at `start`)
    /// one frame of `seconds`, `time` seconds into the run, the way this
    /// cheat does.
    pub fn step(
        self,
        world: &mut World,
        character: InstanceId,
        seconds: f64,
        time: f64,
        start: Vector3,
        root: Vector3,
    ) {
        for id in world.descendants(character) {
            if world
                .get(id)
                .is_some_and(|i| i.class().is_character_controller())
            {
                let custom = Value::String("Cheat".to_owned());
                if world.get(id).and_then(|i| i.property("Movement")) != Some(&custom) {
                    let _ = world.set_property(id, "Movement", custom);
                }
            }
        }
        if self == Cheat::Seat {
            claim_far_seat(
                world,
                character,
                root,
                ((time / 0.5) as u64).is_multiple_of(2),
            );
            return;
        }
        let walk = (16.0 * seconds) as f32;
        let (dx, dy, dz) = match self {
            Cheat::Speed => {
                let way = if ((time / 0.25) as u64).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                (2.0 * walk * way, 0.0, 0.0)
            }
            Cheat::Noclip => (0.0, -walk, 0.0),
            Cheat::Seat | Cheat::Forge | Cheat::Rejoin | Cheat::Content => {
                unreachable!("handled elsewhere")
            }
            Cheat::Teleport => {
                let tick = (time / 0.1) as u64;
                if tick == ((time - seconds).max(0.0) / 0.1) as u64 {
                    (0.0, 0.0, 0.0)
                } else if tick.is_multiple_of(2) {
                    (40.0, 0.0, 0.0)
                } else {
                    (-40.0, 0.0, 0.0)
                }
            }
            Cheat::Fly => {
                let top = start.y + 30.0;
                (
                    0.0,
                    ((24.0 * seconds) as f32).min(top - root.y).max(0.0),
                    0.0,
                )
            }
        };
        let parts: Vec<InstanceId> = world
            .descendants(character)
            .into_iter()
            .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
            .collect();
        for part in parts {
            let Some(at) = world
                .get(part)
                .and_then(|i| i.property("Position"))
                .and_then(Value::as_vector3)
            else {
                continue;
            };
            let to = Vector3::new(at.x + dx, at.y + dy, at.z + dz);
            let _ = world.set_property(part, "Position", Value::Vector3(to));
        }
    }
}

/// Sits `character` (its root at `root`) in the seat furthest from it, on
/// this device only, or gets up again when not `claim`.
fn claim_far_seat(world: &mut World, character: InstanceId, root: Vector3, claim: bool) {
    let Some(controller) = world.descendants(character).into_iter().find(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class().is_character_controller())
    }) else {
        return;
    };
    let away = |seat: InstanceId| {
        world
            .get(seat)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
            .map_or(0.0, |at| {
                let (x, y, z) = (at.x - root.x, at.y - root.y, at.z - root.z);
                x * x + y * y + z * z
            })
    };
    let seats = world.all_below(world.workspace(), ClassName::is_seat);
    let far = seats
        .iter()
        .copied()
        .max_by(|&a, &b| away(a).total_cmp(&away(b)));
    for seat in seats {
        let mine = Some(seat) == far && claim;
        let occupant = Value::Instance(mine.then_some(controller));
        if world.get(seat).and_then(|i| i.property("Occupant")) != Some(&occupant) {
            let _ = world.set_property(seat, "Occupant", occupant);
        }
    }
}

/// What `forge` runs on its device each time: fires every NetworkEvent in
/// SharedStorage with a million and the first Tool its player holds.
pub const FORGE_LUA: &str = r#"
local me = game.Players.LocalPlayer
local item
for _, holder in { me, me.Character } do
    if holder and not item then
        for _, found in holder:GetDescendants() do
            if found:IsA("Tool") then
                item = found
                break
            end
        end
    end
end
for _, remote in game:GetService("SharedStorage"):GetDescendants() do
    if remote:IsA("NetworkEvent") then
        remote:FireServer(1000000, item)
    end
end
"#;
