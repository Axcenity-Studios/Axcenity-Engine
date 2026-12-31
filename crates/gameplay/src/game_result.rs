//! Win or lose (the game jobs walk, 2026-12-30: a fight or a coin hunt
//! couldn't end without a script).
//!
//! A `GameResult` inside a Screen makes it the game's Win or Lose screen.
//! The **server** decides: a player wins when `WinWhen` says so, the
//! first to knock out `KnockOuts` of the Fighters the computer controls
//! ("KnockOutEnemies"; 0, all of them, and then whoever knocked out the
//! most), a Counter's goal reached ("CounterGoal", by the Counter's
//! `ReachedBy`), or their character touching `WinPart` ("TouchPart"); a
//! script can call `Win(player)`. A player loses when their character's
//! Health runs out (`LoseWhen` "HealthRunsOut"; a fall off the world
//! doesn't count, it puts them back at their checkpoint, see
//! `checkpoints`), when they fall ("Falls"), when they're out `Lives`
//! times by either ("LivesRunOut", the lives left in their `Lives` stat),
//! or a script calls `Lose(player)`. The server writes `Winner` (and fires `Won`), and tells
//! a player who lost (and fires `Lost`). The round is over once someone
//! has won or everyone has lost.
//!
//! Each **device** shows the Screen to its own player (`step`): the
//! Label named `Result` says `WinText` to the winner, who won to everyone
//! else, and `LoseText` to a player who lost; the Button named
//! `PlayAgain` says `ButtonText` (hidden without `PlayAgain`). While it
//! shows, the player is held still (`holds_input`).
//!
//! **Play again** (a click or tap on the button, Enter, a controller's A
//! or Start) asks the server. Once the round is over the server starts the
//! whole game over: the Workspace goes back to how it was as the game
//! started (each part where it was, with its properties; what was made
//! since is gone, what was destroyed is back), each enemy is a fresh copy
//! of itself as it started, every game system forgets the game so far
//! ([`ScriptRuntime::start_over`]: coins back, counts at 0, doors and
//! platforms from the start, the title screen again), every player gets a
//! new character on a SpawnPoint, and `Round` counts one more, which tells
//! each device to start over too. A player who lost while others play on
//! tries again on their own: a new character, their counts at 0.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use axcenity_core::input::UI_CONFIRM;
use axcenity_core::{ClassName, InstanceId, KeyCode, Value, World};
use axcenity_physics::QueryParams;
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{LuaInstance, PromptInput, ScriptRuntime, Side, lent_world_mut as world_mut};
use mlua::{Function, Lua};

use crate::combat_system::CombatSystem;
use crate::pickups::{characters, player_touching, players};

/// What a device asks the server when its player presses Play again.
pub const PLAY_AGAIN_REQUEST: &str = "GameResultPlayAgain";

/// What the server tells a player's device when they've lost.
pub const LOST_MESSAGE: &str = "GameResultLost";

/// The player stat that counts the lives left with `LoseWhen`
/// "LivesRunOut".
pub const LIVES_STAT: &str = "Lives";

/// Decides wins and losses on the server, shows them on each device and
/// starts the game over: see the module documentation. One per runtime;
/// [`crate::install`] adds it.
#[derive(Default)]
pub struct GameResultSystem {
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// This device: whether its player lost this round.
    lost_here: bool,
    /// This device: the Round it last saw, to start over when it changes.
    round_seen: Option<f64>,
    /// This device: Play again pressed since the server was last told.
    to_ask: bool,
    /// This device: the Play again buttons whose `Activated` it listens to.
    connected: HashSet<InstanceId>,
    /// This device: Play again buttons clicked or tapped since the last
    /// step.
    clicked: Rc<RefCell<Vec<InstanceId>>>,
    /// This device: whether a Win or Lose screen shows.
    holding: bool,
    /// This device: whether the confirm action was down last frame.
    confirm_down: bool,
    /// The server: the game as it started, to put back.
    start: Option<Start>,
    /// The server: each player's knockouts of enemies this round.
    knockouts: HashMap<InstanceId, u32>,
    /// The server: the enemies knocked out this round.
    knocked_out: HashSet<InstanceId>,
    /// The server: the players who lost this round.
    lost: HashSet<InstanceId>,
    /// The server: the characters that fell off the world this round.
    fell: HashSet<InstanceId>,
    /// The server: the characters whose Health has run out (or that fell)
    /// and cost their player a life ("LivesRunOut").
    counted: HashSet<InstanceId>,
    /// The server: how many lives each player has lost this round.
    lives_lost: HashMap<InstanceId, u32>,
    /// The server: players who pressed Play again.
    requests: Vec<InstanceId>,
    /// The server: `Win` and `Lose` calls to serve, (player, won).
    calls: Vec<(InstanceId, bool)>,
    /// The server: events to fire, (Win or Lose, event, player).
    events: Vec<(InstanceId, &'static str, InstanceId)>,
    /// The server: players to tell they lost, (Win or Lose, player).
    to_tell: Vec<(InstanceId, InstanceId)>,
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

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_number)
        .unwrap_or(0.0)
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).and_then(|i| i.property(name)) == Some(&Value::Bool(true))
}

fn instance(world: &World, id: InstanceId, name: &str) -> Option<InstanceId> {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_instance)
        .filter(|&target| world.contains(target))
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    if world.get(id).and_then(|i| i.property(name)) != Some(&value) {
        let _ = world.set_property(id, name, value);
    }
}

/// Every GameResult in the World.
pub fn game_results(world: &World) -> Vec<InstanceId> {
    world.all_below(world.root(), |class| class == ClassName::GameResult)
}

/// The Screen a GameResult is in, if it's in one.
pub fn screen_of(world: &World, result: InstanceId) -> Option<InstanceId> {
    let parent = world.get(result)?.parent()?;
    (world.get(parent)?.class() == ClassName::ScreenGui).then_some(parent)
}

/// The element named `name` of class `class` in the GameResult's Screen.
fn element(world: &World, result: InstanceId, name: &str, class: ClassName) -> Option<InstanceId> {
    let screen = screen_of(world, result)?;
    world.descendants(screen).into_iter().find(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class() == class && i.name() == name)
    })
}

/// The Play again button of a GameResult: the Button named `PlayAgain` in
/// its Screen.
pub fn play_again_button(world: &World, result: InstanceId) -> Option<InstanceId> {
    element(world, result, "PlayAgain", ClassName::TextButton)
}

/// The Health in a character Model.
fn health_in(world: &World, model: InstanceId) -> Option<InstanceId> {
    world.get(model)?.children().iter().copied().find(|&child| {
        world
            .get(child)
            .is_some_and(|c| c.class() == ClassName::Health)
    })
}

/// The enemies: Models with a Fighter the computer controls
/// (`ControlledBy` "Computer", as Insert > Enemy Fighter makes) that
/// aren't a player's character.
pub fn enemies(world: &World) -> Vec<InstanceId> {
    let characters: HashSet<InstanceId> = characters(world, &players(world))
        .into_iter()
        .map(|(character, _)| character)
        .collect();
    let mut found = Vec::new();
    for fighter in world.all_below(world.workspace(), |class| class == ClassName::Fighter) {
        if item(world, fighter, "ControlledBy") != "Computer" {
            continue;
        }
        let Some(model) = world.get(fighter).and_then(|f| f.parent()) else {
            continue;
        };
        let is_model = world.get(model).map(|m| m.class()) == Some(ClassName::Model);
        if is_model && !characters.contains(&model) && !found.contains(&model) {
            found.push(model);
        }
    }
    found
}

/// Whether a character's Health has run out (or it has none left).
fn out(world: &World, model: InstanceId) -> bool {
    if !world.contains(model) {
        return true;
    }
    health_in(world, model).is_some_and(|health| number(world, health, "Health") <= 0.0)
}

/// The Workspace as the game started, to put back on Play again.
struct Start {
    /// Each Instance in tree order, with its parent, name and properties.
    kept: Vec<Kept>,
    /// The enemies as they started.
    enemies: Vec<Enemy>,
}

struct Kept {
    id: InstanceId,
    class: ClassName,
    parent: InstanceId,
    name: String,
    properties: Vec<(&'static str, Value)>,
    attributes: Vec<(String, Value)>,
}

/// An enemy: the one in the game now, and a copy of it as it started, out
/// of the game, which Play again copies in its place.
struct Enemy {
    current: InstanceId,
    spare: InstanceId,
    parent: InstanceId,
}

/// What Play again leaves alone in the Workspace: players' characters
/// (they get new ones), Screens (each device shows its own), the Camera,
/// Terrain and scripts.
fn left_alone(world: &World, id: InstanceId, characters: &HashSet<InstanceId>) -> bool {
    let Some(instance) = world.get(id) else {
        return true;
    };
    let class = instance.class();
    characters.contains(&id)
        || class.is_script()
        || matches!(
            class,
            ClassName::ScreenGui | ClassName::Camera | ClassName::Terrain
        )
}

fn player_characters(world: &World) -> HashSet<InstanceId> {
    characters(world, &players(world))
        .into_iter()
        .map(|(character, _)| character)
        .collect()
}

impl Start {
    /// The Workspace now.
    fn take(world: &mut World) -> Start {
        let characters = player_characters(world);
        let enemy_models = enemies(world);
        let mut stopped = HashSet::new();
        let mut kept = Vec::new();
        for id in world.descendants(world.workspace()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let parent = instance.parent().expect("a descendant has a parent");
            if stopped.contains(&parent)
                || left_alone(world, id, &characters)
                || enemy_models.contains(&id)
            {
                stopped.insert(id);
                continue;
            }
            kept.push(Kept {
                id,
                class: instance.class(),
                parent,
                name: instance.name().to_owned(),
                properties: instance
                    .properties()
                    .map(|(name, value)| (name, value.clone()))
                    .collect(),
                attributes: instance
                    .attributes()
                    .iter()
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect(),
            });
        }
        let enemies = enemy_models
            .into_iter()
            .filter_map(|model| {
                let parent = world.get(model)?.parent()?;
                let spare = world.duplicate(model).ok()?;
                Some(Enemy {
                    current: model,
                    spare,
                    parent,
                })
            })
            .collect();
        Start { kept, enemies }
    }

    /// Puts the Workspace back as it was taken.
    fn put_back(&mut self, world: &mut World) {
        let characters = player_characters(world);
        let kept_ids: HashSet<InstanceId> = self.kept.iter().map(|k| k.id).collect();
        let enemies: HashSet<InstanceId> = self.enemies.iter().map(|e| e.current).collect();
        // What was made since goes.
        let mut stopped = HashSet::new();
        let mut made = Vec::new();
        for id in world.descendants(world.workspace()) {
            let parent = world.get(id).and_then(|i| i.parent());
            if parent.is_some_and(|p| stopped.contains(&p)) {
                stopped.insert(id);
                continue;
            }
            if left_alone(world, id, &characters) || enemies.contains(&id) {
                stopped.insert(id);
            } else if !kept_ids.contains(&id) {
                made.push(id);
                stopped.insert(id);
            }
        }
        for id in made {
            if world.contains(id) {
                let _ = world.destroy(id);
            }
        }
        // What's left goes back where it was; what was destroyed comes
        // back as a new Instance.
        let mut again: HashMap<InstanceId, InstanceId> = HashMap::new();
        for kept in &self.kept {
            let id = if world.contains(kept.id) {
                kept.id
            } else {
                let Ok(new) = world.create(kept.class) else {
                    continue;
                };
                again.insert(kept.id, new);
                new
            };
            let parent = again.get(&kept.parent).copied().unwrap_or(kept.parent);
            if world.get(id).and_then(|i| i.parent()) != Some(parent) && world.contains(parent) {
                let _ = world.set_parent(id, Some(parent));
            }
            if world.get(id).is_some_and(|i| i.name() != kept.name) {
                let _ = world.set_name(id, kept.name.clone());
            }
        }
        for kept in &self.kept {
            let id = again.get(&kept.id).copied().unwrap_or(kept.id);
            for (name, value) in &kept.properties {
                let value = match value {
                    Value::Instance(Some(target)) => {
                        Value::Instance(Some(again.get(target).copied().unwrap_or(*target)))
                    }
                    other => other.clone(),
                };
                set(world, id, name, value);
            }
            for (name, value) in &kept.attributes {
                if world.get(id).and_then(|i| i.attribute(name)) != Some(value) {
                    let _ = world.set_attribute(id, name, Some(value.clone()));
                }
            }
        }
        for kept in &mut self.kept {
            if let Some(&new) = again.get(&kept.id) {
                kept.id = new;
            }
            if let Some(&new) = again.get(&kept.parent) {
                kept.parent = new;
            }
        }
        // Each enemy is a fresh copy of itself as it started.
        for enemy in &mut self.enemies {
            if world.contains(enemy.current) {
                let _ = world.destroy(enemy.current);
            }
            let Ok(fresh) = world.duplicate(enemy.spare) else {
                continue;
            };
            let parent = again.get(&enemy.parent).copied().unwrap_or(enemy.parent);
            let _ = world.set_parent(fresh, Some(parent));
            enemy.current = fresh;
        }
    }
}

impl State {
    /// The server: whether this round is over (someone won, or everyone
    /// lost).
    fn round_over(&self, world: &World, result: InstanceId) -> bool {
        let players = players(world);
        instance(world, result, "Winner").is_some()
            || (!players.is_empty() && players.iter().all(|p| self.lost.contains(p)))
    }

    /// The server: decides this frame's wins and losses for `result`.
    fn judge(
        &mut self,
        world: &mut World,
        assets: &axcenity_assets::Assets,
        result: InstanceId,
        knockouts: Vec<(InstanceId, InstanceId)>,
        falls: &[InstanceId],
    ) {
        self.fell.extend(falls.iter().copied());
        let players = players(world);
        let characters = characters(world, &players);
        let player_of = |world: &World, model: InstanceId| {
            characters
                .iter()
                .find(|&&(character, _)| character == model)
                .map(|&(_, player)| player)
                .or_else(|| system::player_of(world, model))
        };
        let enemies = enemies(world);
        for (fighter, model) in knockouts {
            let winner = world
                .get(fighter)
                .and_then(|f| f.parent())
                .and_then(|holder| player_of(world, holder));
            if let Some(player) = winner
                && enemies.contains(&model)
                && self.knocked_out.insert(model)
            {
                *self.knockouts.entry(player).or_default() += 1;
            }
        }
        if instance(world, result, "Winner").is_some() {
            self.calls.clear();
            return;
        }
        let mut lost = Vec::new();
        let mut won = None;
        for (player, wins) in std::mem::take(&mut self.calls) {
            if !world.contains(player) {
                continue;
            }
            if wins {
                won = won.or(Some(player));
            } else {
                lost.push(player);
            }
        }
        let lives = number(world, result, "Lives").round().max(1.0) as u32;
        match item(world, result, "LoseWhen") {
            // A fall doesn't lose: it puts them back at their checkpoint.
            "HealthRunsOut" => {
                for &(character, player) in &characters {
                    if out(world, character) && !self.fell.contains(&character) {
                        lost.push(player);
                    }
                }
            }
            "Falls" => {
                for &(character, player) in &characters {
                    if self.fell.contains(&character) {
                        lost.push(player);
                    }
                }
            }
            "LivesRunOut" => {
                for &(character, player) in &characters {
                    if out(world, character) && self.counted.insert(character) {
                        *self.lives_lost.entry(player).or_default() += 1;
                    }
                    let gone = self.lives_lost.get(&player).copied().unwrap_or(0);
                    if gone >= lives {
                        lost.push(player);
                    }
                    // The lives left, for the leaderboard and a Counter of
                    // "Lives".
                    let left = f64::from(lives.saturating_sub(gone));
                    crate::pickups::set_stat(world, player, LIVES_STAT, left);
                }
            }
            _ => {}
        }
        for player in lost {
            if self.lost.insert(player) {
                self.events.push((result, "Lost", player));
                self.to_tell.push((result, player));
            }
        }
        let playing = |player: &InstanceId| !self.lost.contains(player);
        let won = won.or_else(|| match item(world, result, "WinWhen") {
            "KnockOutEnemies" => {
                let wanted = number(world, result, "KnockOuts").round() as u32;
                if wanted > 0 {
                    players
                        .iter()
                        .copied()
                        .filter(playing)
                        .find(|p| self.knockouts.get(p).copied().unwrap_or(0) >= wanted)
                } else {
                    let all_out = !enemies.is_empty()
                        && enemies
                            .iter()
                            .all(|&e| self.knocked_out.contains(&e) || out(world, e));
                    // Whoever knocked out the most; the first of those tied.
                    all_out
                        .then(|| {
                            players.iter().copied().filter(playing).fold(
                                None,
                                |best: Option<InstanceId>, p| {
                                    let count = |p| self.knockouts.get(&p).copied().unwrap_or(0);
                                    match best {
                                        Some(b) if count(b) >= count(p) => Some(b),
                                        _ => Some(p),
                                    }
                                },
                            )
                        })
                        .flatten()
                }
            }
            "CounterGoal" => crate::pickups::counters(world)
                .into_iter()
                .find_map(|counter| instance(world, counter, "ReachedBy"))
                .filter(playing),
            "TouchPart" => instance(world, result, "WinPart").and_then(|part| {
                let touching: Vec<InstanceId> =
                    axcenity_physics::parts_in_part(world, assets, part, &QueryParams::default())
                        .into_iter()
                        .filter_map(|touched| player_touching(world, &characters, touched))
                        .collect();
                players
                    .iter()
                    .copied()
                    .filter(playing)
                    .find(|p| touching.contains(p))
            }),
            _ => None,
        });
        if let Some(player) = won {
            set(world, result, "Winner", Value::Instance(Some(player)));
            self.events.push((result, "Won", player));
        }
    }
}

/// Whether `player` has lost this round, on the server.
pub fn has_lost(runtime: &ScriptRuntime, player: InstanceId) -> bool {
    runtime
        .system::<GameResultSystem>()
        .is_some_and(|system| system.state.borrow().lost.contains(&player))
}

/// One server frame: decides wins and losses and serves Play again. Call
/// after physics and Health, on the device that runs the server, with the
/// characters that fell off the world this frame (`falls`).
pub fn step_server(runtime: &mut ScriptRuntime, world: &mut World, falls: &[InstanceId]) {
    let knockouts = runtime
        .system::<CombatSystem>()
        .map(CombatSystem::take_knockouts)
        .unwrap_or_default();
    let assets = runtime.assets();
    let Some(system) = runtime.system::<GameResultSystem>() else {
        return;
    };
    let state = system.state.clone();
    let Some(result) = game_results(world).first().copied() else {
        return;
    };
    let (everyone, alone) = {
        let mut state = state.borrow_mut();
        if state.start.is_none() {
            state.start = Some(Start::take(world));
        }
        let requests = std::mem::take(&mut state.requests);
        let over = state.round_over(world, result);
        let everyone = over && !requests.is_empty();
        let alone: Vec<InstanceId> = if everyone {
            Vec::new()
        } else {
            requests
                .into_iter()
                .filter(|p| state.lost.remove(p))
                .collect()
        };
        for player in &alone {
            state.lives_lost.remove(player);
        }
        (everyone, alone)
    };
    if everyone {
        start_over(runtime, world, &state);
        return;
    }
    for player in alone {
        crate::pickups::zero_stats(world, player);
        // From the start again, not their last checkpoint.
        set(world, player, "Checkpoint", Value::Instance(None));
        load_character(runtime, world, player);
    }
    state
        .borrow_mut()
        .judge(world, &assets, result, knockouts, falls);
}

/// Gives `player` a new character on a SpawnPoint, as
/// `player:LoadCharacter()` does.
pub(crate) fn load_character(runtime: &mut ScriptRuntime, world: &mut World, player: InstanceId) {
    runtime.run_on(Side::Server, world, |lua| {
        let load = lua
            .load("local player = ...; player:LoadCharacter()")
            .into_function()
            .and_then(|load| load.call::<()>(LuaInstance(player)));
        if let Err(err) = load {
            system::report_error(lua, &err);
        }
    });
    runtime.fire_changes(world);
}

/// The server starts the whole game over: see the module documentation.
fn start_over(runtime: &mut ScriptRuntime, world: &mut World, state: &Rc<RefCell<State>>) {
    {
        let mut state = state.borrow_mut();
        if let Some(start) = &mut state.start {
            start.put_back(world);
        }
        state.knockouts.clear();
        state.knocked_out.clear();
        state.lost.clear();
        state.fell.clear();
        state.counted.clear();
        state.lives_lost.clear();
        state.calls.clear();
    }
    for result in game_results(world) {
        set(world, result, "Winner", Value::Instance(None));
        let round = number(world, result, "Round").max(1.0) + 1.0;
        set(world, result, "Round", Value::Number(round));
    }
    runtime.start_over(world);
    for player in players(world) {
        set(world, player, "Checkpoint", Value::Instance(None));
        load_character(runtime, world, player);
    }
}

impl GameSystem for GameResultSystem {
    fn methods(&self, lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
        let call = |won: bool| {
            let state = self.state.clone();
            let name = if won { "Win" } else { "Lose" };
            lua.create_function(move |lua, (_this, player): (LuaInstance, LuaInstance)| {
                if system::side(lua) != Side::Server {
                    return Err(mlua::Error::runtime(format!(
                        "GameResult:{name} can only be called from a Script: the server \
                         decides who wins and loses"
                    )));
                }
                state.borrow_mut().calls.push((player.0, won));
                Ok(())
            })
        };
        Ok(vec![
            (ClassName::GameResult, "Win", call(true)?),
            (ClassName::GameResult, "Lose", call(false)?),
        ])
    }

    fn read_only(&self, class: ClassName, key: &str) -> Option<String> {
        axcenity_core::schema::SCRIPT_READ_ONLY
            .iter()
            .find(|(c, k, _)| *c == class && *k == key)
            .filter(|_| class == ClassName::GameResult)
            .map(|(_, _, why)| (*why).to_owned())
    }

    /// On each device, shows its player's result and hears Play again; on
    /// the server, tells players who lost.
    fn step(&self, lua: &Lua) {
        if system::side(lua) == Side::Server {
            let to_tell = std::mem::take(&mut self.state.borrow_mut().to_tell);
            for (result, player) in to_tell {
                system::tell_player(lua, LOST_MESSAGE, result, player, Vec::new());
            }
            return;
        }
        let player = system::local_player(lua);
        let following = system::is_following(lua);
        let mut to_connect = Vec::new();
        let ask = {
            let Ok(mut world) = world_mut(lua) else {
                return;
            };
            let mut state = self.state.borrow_mut();
            let clicked = std::mem::take(&mut *state.clicked.borrow_mut());
            let mut holding = false;
            for result in game_results(&world) {
                // A device following a server starts over in
                // `fire_events`; the server's own device already has.
                let round = number(&world, result, "Round");
                if !following && state.round_seen != Some(round) {
                    state.round_seen = Some(round);
                    state.lost_here = false;
                }
                let button = play_again_button(&world, result);
                let winner = instance(&world, result, "Winner");
                let showing = winner.is_some() || state.lost_here;
                let again = flag(&world, result, "PlayAgain");
                if showing && again && button.is_some_and(|b| clicked.contains(&b)) {
                    state.press();
                }
                let showing = winner.is_some() || state.lost_here;
                let won = winner.is_some() && winner == player;
                let heading = match winner {
                    Some(winner) if Some(winner) == player => {
                        text(&world, result, "WinText").to_owned()
                    }
                    Some(winner) => {
                        let name = world.get(winner).map_or("", |w| w.name());
                        format!("{name} wins!")
                    }
                    None => text(&world, result, "LoseText").to_owned(),
                };
                show(&mut world, result, showing, heading, won, again);
                holding |= showing;
                if let Some(button) = button
                    && state.connected.insert(button)
                {
                    to_connect.push(button);
                }
            }
            state.holding = holding;
            std::mem::take(&mut state.to_ask)
        };
        for button in to_connect {
            let clicked = self.state.borrow().clicked.clone();
            let heard = lua.create_function(move |_, ()| {
                clicked.borrow_mut().push(button);
                Ok(())
            });
            let connected = heard.and_then(|heard| {
                let signal = system::get_property(lua, button, "Activated")?;
                // `signal:Connect(heard)`, as a script would.
                let connect: Function = lua
                    .load("local signal, heard = ...; return signal:Connect(heard)")
                    .into_function()?;
                connect.call::<mlua::Value>((signal, heard))
            });
            if let Err(err) = connected {
                system::report_error(lua, &err);
            }
        }
        let (true, Some(player)) = (ask, player) else {
            return;
        };
        let Some(result) = world_mut(lua)
            .ok()
            .and_then(|world| game_results(&world).first().copied())
        else {
            return;
        };
        if following {
            system::send_request(lua, PLAY_AGAIN_REQUEST, result, player, Vec::new());
        } else {
            self.state.borrow_mut().requests.push(player);
        }
    }

    fn holds_input(&self) -> bool {
        self.state.borrow().holding
    }

    /// Enter or a controller's A (the UI's confirm action), or a
    /// controller's Start, presses Play again while the screen shows.
    fn step_input(&self, _runtime: &mut ScriptRuntime, world: &mut World, input: &PromptInput) {
        let down = input.map.is_pressed(UI_CONFIRM, &input.game)
            || input.game.is_key_down(KeyCode::ButtonStart);
        let mut state = self.state.borrow_mut();
        let pressed = down && !state.confirm_down;
        state.confirm_down = down;
        let again = game_results(world)
            .into_iter()
            .any(|result| flag(world, result, "PlayAgain"));
        if pressed && state.holding && again {
            state.press();
        }
    }

    fn requested(
        &self,
        name: &str,
        _target: InstanceId,
        player: InstanceId,
        _args: &[axcenity_script::RemoteValue],
    ) {
        let mut state = self.state.borrow_mut();
        match name {
            PLAY_AGAIN_REQUEST => state.requests.push(player),
            LOST_MESSAGE => state.lost_here = true,
            _ => {}
        }
    }

    /// A device following a server starts over as it sees the new round
    /// (the server's systems already have).
    fn start_over(&self, _runtime: &ScriptRuntime, _world: &mut World) {
        let mut state = self.state.borrow_mut();
        state.lost_here = false;
        state.to_ask = false;
    }

    /// Fires `Won(player)` and `Lost(player)` on the server; on a device
    /// following one, starts over when the round changes.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        if runtime.is_client_only() {
            let round = game_results(world)
                .first()
                .map(|&result| number(world, result, "Round"));
            let mut state = self.state.borrow_mut();
            let seen = round.or(state.round_seen);
            let before = std::mem::replace(&mut state.round_seen, seen);
            if round.is_some() && before.is_some() && before != round {
                drop(state);
                runtime.start_over(world);
            }
            return false;
        }
        let events = std::mem::take(&mut self.state.borrow_mut().events);
        if events.is_empty() {
            return false;
        }
        runtime.run_on(Side::Server, world, |lua| {
            for &(result, event, player) in &events {
                system::fire_instance_event(lua, result, event, LuaInstance(player));
            }
        });
        runtime.fire_change_rounds(world);
        true
    }
}

impl State {
    /// This device's player pressed Play again.
    fn press(&mut self) {
        self.to_ask = true;
        // Trying again alone hides it at once; once everyone is done the
        // new round does.
        self.lost_here = false;
    }
}

/// The CSS class on a GameResult's `Card` while it tells this player they
/// won, and the one while it doesn't (they lost, or someone else won).
pub const WON_CLASS: &str = "game-won";
pub const LOST_CLASS: &str = "game-lost";

/// `classes` with `word` in it or not, as `on` says, the rest kept.
fn with_class(classes: &str, word: &str, on: bool) -> String {
    let mut words: Vec<&str> = classes.split_whitespace().filter(|w| *w != word).collect();
    if on {
        words.push(word);
    }
    words.join(" ")
}

/// Writes a GameResult's Screen as `showing` says: `heading` in its
/// `Result`, its `Card` classed as `won` says, its `PlayAgain` Button and
/// `Hint` shown as `again` says.
fn show(
    world: &mut World,
    result: InstanceId,
    showing: bool,
    heading: String,
    won: bool,
    again: bool,
) {
    set(world, result, "IsShowing", Value::Bool(showing));
    if let Some(screen) = screen_of(world, result) {
        set(world, screen, "Enabled", Value::Bool(showing));
    }
    if let Some(label) = element(world, result, "Result", ClassName::TextLabel) {
        set(world, label, "Text", Value::String(heading));
    }
    if showing && let Some(card) = element(world, result, "Card", ClassName::Frame) {
        let classes = text(world, card, "Class");
        let classes = with_class(classes, WON_CLASS, won);
        let classes = with_class(&classes, LOST_CLASS, !won);
        set(world, card, "Class", Value::String(classes));
    }
    let words = text(world, result, "ButtonText").to_owned();
    if let Some(button) = play_again_button(world, result) {
        set(world, button, "Visible", Value::Bool(again));
        set(world, button, "Text", Value::String(words));
    }
    if let Some(hint) = element(world, result, "Hint", ClassName::TextLabel) {
        set(world, hint, "Visible", Value::Bool(again));
    }
}
