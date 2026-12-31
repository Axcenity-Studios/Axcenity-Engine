//! Pickups and Counters (the game jobs walk, 2026-12-30: collecting ten
//! coins and seeing the count needed a script).
//!
//! A `Pickup` inside a part makes it something players collect by
//! walking into it. The **server** decides: each frame (`step_server`,
//! from `character_system::step_health`) it looks for player characters
//! touching each Pickup's part, and the first player found (in Players
//! order) gets it: `Amount` is added to their `Stat` (a number in their
//! `leaderstats`, made when it's missing, so the leaderboard shows it
//! too), `IsCollected` turns on, the part hides, its ParticleEmitters give
//! off a sparkle, and `Collected(player)` fires. So two players can't take
//! one coin, and a player's device can't change a score: the values are
//! the server's and replicate down. With `RespawnTime` it comes back that
//! many seconds later.
//!
//! A `Counter` on a Screen counts one stat. The server works out its
//! `Total` (every Pickup of its stat when `Goal` is "AllOfThem", else
//! `GoalNumber`) and the first Player to reach it (`ReachedBy`, firing
//! `GoalReached(player)`): with a number, the first whose stat gets
//! there; with all of them, once they're all collected, whoever collected
//! the most. Each device writes the Counter's `Text` for its own player
//! (`step`): "Coins 3 / 10", then its `Message` for the player who
//! reached the goal and "<name> reached the goal" for everyone else, when
//! `AtGoal` is "ShowMessage".

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_physics::QueryParams;
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{LuaInstance, ScriptRuntime, Side, lent_world_mut as world_mut};
use mlua::Lua;

/// The folder of player stats the leaderboard shows.
pub const STATS: &str = "leaderstats";

/// How many sparkle particles a collected Pickup's emitters give off.
const SPARKLE: u32 = 14;

/// Collects Pickups and settles Counters on the server, and writes each
/// Counter's text on every device: see the module documentation. One per
/// runtime; [`crate::install`] adds it.
#[derive(Default)]
pub struct PickupSystem {
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// Seconds the server has stepped: what RespawnTime counts in.
    clock: f64,
    /// Each collected Pickup's game time when it was collected.
    collected_at: HashMap<InstanceId, f64>,
    /// Each hidden part's Transparency before it hid.
    shown: HashMap<InstanceId, f64>,
    /// Events to fire on the server: (instance, event, player).
    events: Vec<(InstanceId, &'static str, InstanceId)>,
    /// Emitters to sparkle on the server, which shares them.
    sparkles: Vec<InstanceId>,
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).and_then(|i| i.property(name)) == Some(&Value::Bool(true))
}

fn text<'a>(world: &'a World, id: InstanceId, name: &str) -> &'a str {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn item<'a>(world: &'a World, id: InstanceId, name: &str) -> &'a str {
    match world.get(id).and_then(|i| i.property(name)) {
        Some(Value::EnumItem(item)) => &item.item,
        _ => "",
    }
}

/// Every Pickup in the World.
pub fn pickups(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::Pickup)
}

/// Every Counter in the game.
pub fn counters(world: &World) -> Vec<InstanceId> {
    world.all_below(world.root(), |class| class == ClassName::Counter)
}

/// The part a Pickup is in, if it's in one.
fn part_of(world: &World, pickup: InstanceId) -> Option<InstanceId> {
    let parent = world.get(pickup)?.parent()?;
    world
        .get(parent)
        .is_some_and(|p| p.class().is_base_part())
        .then_some(parent)
}

/// `player`'s stat `name` (0 when they haven't got one).
pub fn stat(world: &World, player: InstanceId, name: &str) -> f64 {
    world
        .find_first_child(player, STATS)
        .and_then(|stats| world.find_first_child(stats, name))
        .map_or(0.0, |value| number(world, value, "Value"))
}

/// Adds `amount` to `player`'s stat `name`, making their `leaderstats`
/// folder and the IntValue when they're missing.
pub fn add_to_stat(world: &mut World, player: InstanceId, name: &str, amount: f64) {
    let stats = match world.find_first_child(player, STATS) {
        Some(stats) => stats,
        None => {
            let Ok(stats) = world.create(ClassName::Folder) else {
                return;
            };
            let _ = world.set_name(stats, STATS);
            if world.set_parent(stats, Some(player)).is_err() {
                return;
            }
            stats
        }
    };
    let value = match world.find_first_child(stats, name) {
        Some(value) => value,
        None => {
            let Ok(value) = world.create(ClassName::IntValue) else {
                return;
            };
            let _ = world.set_name(value, name);
            if world.set_parent(value, Some(stats)).is_err() {
                return;
            }
            value
        }
    };
    let now = number(world, value, "Value");
    let _ = world.set_property(value, "Value", Value::Number(now + amount));
}

/// Each player's character: (character, player).
pub(crate) fn characters(world: &World, players: &[InstanceId]) -> Vec<(InstanceId, InstanceId)> {
    players
        .iter()
        .filter_map(|&player| {
            let character = world.get(player)?.property("Character")?.as_instance()?;
            world.contains(character).then_some((character, player))
        })
        .collect()
}

/// The Player whose character `part` is in, if any.
pub(crate) fn player_touching(
    world: &World,
    characters: &[(InstanceId, InstanceId)],
    part: InstanceId,
) -> Option<InstanceId> {
    characters
        .iter()
        .find(|&&(character, _)| part == character || world.is_descendant_of(part, character))
        .map(|&(_, player)| player)
}

/// The Players, in order.
pub(crate) fn players(world: &World) -> Vec<InstanceId> {
    world
        .get(world.players())
        .map_or_else(Vec::new, |p| p.children().to_vec())
        .into_iter()
        .filter(|&p| world.get(p).is_some_and(|p| p.class() == ClassName::Player))
        .collect()
}

/// Shows or hides a Pickup's part, keeping the Transparency it had.
fn show(world: &mut World, shown: &mut HashMap<InstanceId, f64>, part: InstanceId, on: bool) {
    if on {
        if let Some(before) = shown.remove(&part) {
            let _ = world.set_property(part, "Transparency", Value::Number(before));
        }
    } else {
        shown
            .entry(part)
            .or_insert_with(|| number(world, part, "Transparency"));
        let _ = world.set_property(part, "Transparency", Value::Number(1.0));
    }
}

/// The goal a Counter counts to now: every Pickup of its stat with
/// "AllOfThem", else its GoalNumber (0: none).
pub fn total_of(world: &World, counter: InstanceId) -> f64 {
    let stat = text(world, counter, "Stat");
    if item(world, counter, "Goal") == "Number" {
        return number(world, counter, "GoalNumber").round().max(0.0);
    }
    pickups(world)
        .into_iter()
        .filter(|&p| text(world, p, "Stat") == stat)
        .count() as f64
}

/// Whether a Counter's goal is "AllOfThem" while a Pickup of its stat
/// comes back (`RespawnTime`): then they're never all gone at once, so it
/// needs a number. The editor says so on its card.
pub fn needs_a_number(world: &World, counter: InstanceId) -> bool {
    let stat = text(world, counter, "Stat");
    item(world, counter, "Goal") != "Number"
        && pickups(world)
            .into_iter()
            .any(|p| text(world, p, "Stat") == stat && number(world, p, "RespawnTime") > 0.0)
}

/// One server frame of `seconds`: collects, brings back and settles
/// goals. Call after physics, on the device that runs the server.
pub fn step_server(runtime: &mut ScriptRuntime, world: &mut World, seconds: f64) {
    let assets = runtime.assets();
    let Some(system) = runtime.system::<PickupSystem>() else {
        return;
    };
    let mut state = system.state.borrow_mut();
    state.clock += seconds.max(0.0);
    let now = state.clock;
    let players = players(world);
    let characters = characters(world, &players);
    for pickup in pickups(world) {
        let Some(part) = part_of(world, pickup) else {
            continue;
        };
        if flag(world, pickup, "IsCollected") {
            let respawn = number(world, pickup, "RespawnTime");
            let since = *state.collected_at.entry(pickup).or_insert(now);
            if respawn > 0.0 && now - since + system::TOLERANCE_SECONDS >= respawn {
                state.collected_at.remove(&pickup);
                let _ = world.set_property(pickup, "IsCollected", Value::Bool(false));
                show(world, &mut state.shown, part, true);
            }
            continue;
        }
        if !flag(world, pickup, "Enabled") {
            continue;
        }
        let touching: Vec<InstanceId> =
            axcenity_physics::parts_in_part(world, &assets, part, &QueryParams::default())
                .into_iter()
                .filter_map(|touched| player_touching(world, &characters, touched))
                .collect();
        // The first in Players order, so it's the same every run.
        let Some(player) = players.iter().copied().find(|p| touching.contains(p)) else {
            continue;
        };
        let name = text(world, pickup, "Stat").to_owned();
        let amount = number(world, pickup, "Amount");
        add_to_stat(world, player, &name, amount);
        let _ = world.set_property(pickup, "IsCollected", Value::Bool(true));
        state.collected_at.insert(pickup, now);
        show(world, &mut state.shown, part, false);
        state.events.push((pickup, "Collected", player));
        let emitters: Vec<InstanceId> = world
            .descendants_iter(part)
            .filter(|&id| world.get(id).map(|i| i.class()) == Some(ClassName::ParticleEmitter))
            .collect();
        state.sparkles.extend(emitters);
    }
    for counter in counters(world) {
        let total = total_of(world, counter);
        if number(world, counter, "Total") != total {
            let _ = world.set_property(counter, "Total", Value::Number(total));
        }
        let reached = world
            .get(counter)
            .and_then(|c| c.property("ReachedBy"))
            .and_then(Value::as_instance);
        if reached.is_some() || total <= 0.0 {
            continue;
        }
        let stat_name = text(world, counter, "Stat").to_owned();
        let winner = if item(world, counter, "Goal") == "Number" {
            players
                .iter()
                .copied()
                .find(|&p| stat(world, p, &stat_name) >= total)
        } else {
            let all_gone = pickups(world)
                .into_iter()
                .filter(|&p| text(world, p, "Stat") == stat_name)
                .all(|p| flag(world, p, "IsCollected"));
            all_gone
                .then(|| {
                    // Whoever collected the most; the first of those tied.
                    players
                        .iter()
                        .copied()
                        .fold(None, |best: Option<InstanceId>, p| match best {
                            Some(b) if stat(world, b, &stat_name) >= stat(world, p, &stat_name) => {
                                Some(b)
                            }
                            _ => Some(p),
                        })
                })
                .flatten()
        };
        if let Some(player) = winner {
            let _ = world.set_property(counter, "ReachedBy", Value::Instance(Some(player)));
            state.events.push((counter, "GoalReached", player));
        }
    }
}

/// Sets `player`'s stats that Pickups and Counters count back to 0 (a
/// player trying again on their own).
pub(crate) fn zero_stats(world: &mut World, player: InstanceId) {
    let names = stat_names(world);
    zero(world, player, &names);
}

/// The stat names Pickups add to and Counters count.
fn stat_names(world: &World) -> Vec<String> {
    let mut names: Vec<String> = pickups(world)
        .into_iter()
        .chain(counters(world))
        .map(|id| text(world, id, "Stat").to_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn zero(world: &mut World, player: InstanceId, names: &[String]) {
    for name in names {
        if let Some(value) = world
            .find_first_child(player, STATS)
            .and_then(|stats| world.find_first_child(stats, name))
        {
            let _ = world.set_property(value, "Value", Value::Number(0.0));
        }
    }
}

/// Whether a Counter's goal was every Pickup ("AllOfThem") and more than
/// one player collected them: a goal the players reached together (the
/// first-game walk, 2026-12-30: two players shared five coins, and the
/// one with three was told "You got them all!").
pub fn found_together(world: &World, counter: InstanceId) -> bool {
    let stat_name = text(world, counter, "Stat");
    item(world, counter, "Goal") != "Number"
        && players(world)
            .into_iter()
            .filter(|&p| stat(world, p, stat_name) > 0.0)
            .count()
            > 1
}

/// What a Counter shows to `player` (`None`: no local player, as on a
/// server with nobody playing on it).
pub fn counter_text(world: &World, counter: InstanceId, player: Option<InstanceId>) -> String {
    let reached = world
        .get(counter)
        .and_then(|c| c.property("ReachedBy"))
        .and_then(Value::as_instance)
        .filter(|&p| world.contains(p));
    // When reaching the goal wins the game, Win or Lose says so instead.
    let wins = crate::game_result::game_results(world)
        .into_iter()
        .any(|result| item(world, result, "WinWhen") == "CounterGoal");
    if let Some(winner) = reached
        && item(world, counter, "AtGoal") == "ShowMessage"
        && !wins
    {
        return if found_together(world, counter) {
            let total = number(world, counter, "Total").round() as i64;
            format!("All {total} found together!")
        } else if Some(winner) == player {
            text(world, counter, "Message").to_owned()
        } else {
            let name = world.get(winner).map_or("", |w| w.name());
            format!("{name} reached the goal")
        };
    }
    let label = text(world, counter, "Label");
    let count = player.map_or(0.0, |p| stat(world, p, text(world, counter, "Stat")));
    let total = number(world, counter, "Total");
    let count = count.round() as i64;
    if total > 0.0 {
        format!("{label} {count} / {}", total.round() as i64)
    } else {
        format!("{label} {count}")
    }
}

impl GameSystem for PickupSystem {
    /// Each device writes its Counters' text for its own player.
    fn step(&self, lua: &Lua) {
        if system::side(lua) != Side::Client {
            return;
        }
        let player = system::local_player(lua);
        let Ok(mut world) = world_mut(lua) else {
            return;
        };
        for counter in counters(&world) {
            let shown = counter_text(&world, counter, player);
            if text(&world, counter, "Text") != shown {
                let _ = world.set_property(counter, "Text", Value::String(shown));
            }
        }
    }

    fn read_only(&self, class: ClassName, key: &str) -> Option<String> {
        axcenity_core::schema::SCRIPT_READ_ONLY
            .iter()
            .find(|(c, k, _)| *c == class && *k == key)
            .filter(|_| matches!(class, ClassName::Pickup | ClassName::Counter))
            .map(|(_, _, why)| (*why).to_owned())
    }

    /// Puts every Pickup back, every Counter's ReachedBy back to nil and
    /// every player's stats of those Counters' and Pickups' names to 0 (on
    /// the server, which shares them).
    fn start_over(&self, runtime: &ScriptRuntime, world: &mut World) {
        if runtime.is_client_only() {
            return;
        }
        let mut state = self.state.borrow_mut();
        for pickup in pickups(world) {
            if let Some(part) = part_of(world, pickup) {
                show(world, &mut state.shown, part, true);
            }
            let _ = world.set_property(pickup, "IsCollected", Value::Bool(false));
        }
        state.shown.clear();
        state.collected_at.clear();
        state.events.clear();
        for counter in counters(world) {
            let _ = world.set_property(counter, "ReachedBy", Value::Instance(None));
        }
        let names = stat_names(world);
        for player in players(world) {
            zero(world, player, &names);
        }
    }

    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        if runtime.is_client_only() {
            return false;
        }
        let (events, sparkles) = {
            let mut state = self.state.borrow_mut();
            (
                std::mem::take(&mut state.events),
                std::mem::take(&mut state.sparkles),
            )
        };
        if events.is_empty() && sparkles.is_empty() {
            return false;
        }
        runtime.run_on(Side::Server, world, |lua| {
            for &emitter in &sparkles {
                system::emit_particles(lua, emitter, SPARKLE);
            }
            for &(id, event, player) in &events {
                system::fire_instance_event(lua, id, event, LuaInstance(player));
            }
        });
        runtime.fire_change_rounds(world);
        !events.is_empty()
    }
}
