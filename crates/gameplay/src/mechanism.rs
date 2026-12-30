//! Mechanisms (interactive props): doors, drawers, lids, hatches, valves
//! and shutters that open and close during Play.
//!
//! A `Mechanism` inside a part or a Model turns its parts around its
//! `Pivot` Attachment's X axis (`Motion` Hinge) or slides them along it
//! (Slide), by `OpenAmount` while `IsOpen`. The parts are where they were
//! placed while it's closed: the first step on the server takes that pose
//! as the closed one ([`Run`]), and from then on moves them toward the
//! target over `OpenTime` seconds, eased, writing `Openness` as it goes.
//! Only the server moves them (a device following a server sees its moves
//! by replication), so every player sees the same door.
//!
//! With `Interactive`, the step makes an InteractPrompt in the part (its
//! `Prompt`, unless one is set) whose text follows the state. Triggering
//! it asks the server to toggle ([`TOGGLE_REQUEST`]); the server checks
//! the player is in reach, the lock (a player holding `KeyItem` unlocks
//! it) and the power, and fires `Denied` when it refuses.
//!
//! With `Opens` "WhenNear" it makes no prompt: the server opens it as a
//! player walks up and closes it a second after the last one leaves
//! (`crate::doors`, `Approach`).
//!
//! `Opened`, `Closed` and `StateChanged` fire on each side as it sees
//! `IsOpen` and `IsLocked` change, so they fire on players' devices too,
//! from the replicated values. Scripts call `Open`, `Close`, `Toggle`,
//! `Lock` and `Unlock`.
//!
//! The same open/closed/locked names are on floor-plan doors
//! (`PlanOpening`), whose leaves every device swings itself; their
//! `DoorSystem` refuses a locked door with [`deny`] and may use
//! [`has_key`].

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::system::{self, LuaCFrame, destroyed};
use axcenity_script::{
    GameSystem, LuaInstance, PromptInput, ScriptRuntime, Side, lent_world_mut as world_mut,
};
use glam::{Quat, Vec3};
use mlua::{Function, Lua};

use crate::items;

/// The request a player's device sends to toggle a Mechanism through its
/// prompt (`MessageKind::Request`), with the Mechanism as its target.
pub const TOGGLE_REQUEST: &str = "ToggleMechanism";

/// The name of the InteractPrompt a Mechanism makes for itself. Its
/// `ActionText` follows the state; a prompt of another name keeps its own.
pub const PROMPT_NAME: &str = "MechanismPrompt";

/// Units past a prompt's `MaxActivationDistance` the server still accepts
/// a player's toggle from: the player moved a little since their device
/// asked.
const REACH_SLACK: f32 = 5.0;

/// The longest step the motion takes at once, in seconds, so a frame
/// hitch doesn't make a door jump.
const MAX_STEP: f64 = 0.25;

/// Why a player couldn't use a Mechanism: `Denied`'s second argument.
pub const LOCKED: &str = "Locked";
pub const NO_POWER: &str = "NoPower";

/// Mechanisms: see the module documentation. One per runtime;
/// [`crate::install`] adds it.
#[derive(Clone, Default)]
pub struct MechanismSystem {
    state: Shared,
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    /// The server's runs, by Mechanism.
    runs: BTreeMap<InstanceId, Run>,
    /// Players' toggles to serve: (player, Mechanism).
    requests: Vec<(InstanceId, InstanceId)>,
    /// `Denied` events to fire on the server: (Mechanism, player, why).
    denied: Vec<(InstanceId, InstanceId, &'static str)>,
    /// What each side last saw of each Mechanism's IsOpen and IsLocked,
    /// so its events fire once per change.
    seen: [BTreeMap<InstanceId, Seen>; 2],
    /// The server's game time at its last step.
    last_step: Option<f64>,
    /// Those that open as players walk up (`Opens` "WhenNear").
    approach: crate::doors::Approach,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    open: bool,
    locked: bool,
}

/// How a Mechanism moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Hinge,
    Slide,
}

impl Motion {
    fn of(value: Option<&Value>) -> Self {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Slide" => Motion::Slide,
            _ => Motion::Hinge,
        }
    }

    /// The pivot's move at `amount` (degrees or units) along its X axis.
    fn at(self, amount: f32) -> LuaCFrame {
        match self {
            Motion::Hinge => LuaCFrame::new(Vec3::ZERO, Quat::from_rotation_x(amount.to_radians())),
            Motion::Slide => LuaCFrame::new(Vec3::X * amount, Quat::IDENTITY),
        }
    }
}

/// What a run was made for: when any of it changes, it's made again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RunKey {
    parent: InstanceId,
    pivot: Option<InstanceId>,
    motion: Motion,
}

/// A Mechanism the server is moving.
struct Run {
    key: RunKey,
    /// The pivot's frame while closed. It follows its Attachment when that
    /// is on a part this run doesn't move (a frame, or a part an outer
    /// Mechanism moves).
    pivot: LuaCFrame,
    follows_pivot: bool,
    /// Each part moved, and where it is from the closed pivot.
    parts: Vec<(InstanceId, LuaCFrame)>,
    /// How far along it is, 0 to 1, before easing.
    progress: f32,
    /// What was last written: the pivot, and how far it had moved.
    written: Option<(LuaCFrame, f32)>,
    /// The game time it was last found fully open, for AutoCloseDelay.
    open_since: Option<f64>,
}

/// A Mechanism's settings, read once a step.
struct Settings {
    motion: Motion,
    pivot: Option<InstanceId>,
    open_amount: f32,
    open_time: f64,
    open: bool,
    locked: bool,
    powered: bool,
    auto_close: f64,
    interactive: bool,
    prompt: Option<InstanceId>,
    key_item: String,
}

impl Settings {
    fn of(world: &World, id: InstanceId) -> Option<Self> {
        let m = world.get(id)?;
        let flag = |name: &str| m.property(name) == Some(&Value::Bool(true));
        let number = |name: &str| {
            m.property(name)
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(0.0)
        };
        let instance = |name: &str| {
            m.property(name)
                .and_then(Value::as_instance)
                .filter(|&id| world.contains(id))
        };
        Some(Self {
            motion: Motion::of(m.property("Motion")),
            pivot: instance("Pivot"),
            open_amount: number("OpenAmount") as f32,
            open_time: number("OpenTime").max(0.0),
            open: flag("IsOpen"),
            locked: flag("IsLocked"),
            powered: !flag("NeedsPower") || flag("IsPowered"),
            auto_close: number("AutoCloseDelay").max(0.0),
            interactive: flag("Interactive"),
            prompt: instance("Prompt"),
            key_item: match m.property("KeyItem") {
                Some(Value::String(item)) => item.trim().to_owned(),
                _ => String::new(),
            },
        })
    }

    /// What its own prompt says.
    fn action_text(&self) -> &'static str {
        match () {
            _ if self.locked && !self.key_item.is_empty() => "Unlock",
            _ if self.locked => "Locked",
            _ if !self.powered => "No power",
            _ if self.open => "Close",
            _ => "Open",
        }
    }
}

/// Every Mechanism in the Workspace, outer ones before those inside them.
fn mechanisms(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| class == ClassName::Mechanism)
}

/// What fires Opened, Closed and StateChanged: every Mechanism, and every
/// floor plan PlanOpening (its door's leaves swing on each device, by
/// `procedural::doors`, but it shares a Mechanism's state and events).
fn watched(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), |class| {
        matches!(class, ClassName::Mechanism | ClassName::PlanOpening)
    })
}

fn is_part(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .is_some_and(|instance| instance.class().is_base_part())
}

/// The parts a Mechanism in `parent` moves: a part and what's welded to
/// it, or every part in a Model.
fn moved_parts(world: &World, parent: InstanceId) -> Vec<InstanceId> {
    if is_part(world, parent) {
        axcenity_physics::assembly::connected_parts(world, parent, true)
    } else {
        world
            .descendants_iter(parent)
            .filter(|&id| is_part(world, id))
            .collect()
    }
}

/// An Attachment's frame in the world, and the part it's on.
fn attachment_frame(world: &World, attachment: InstanceId) -> Option<(LuaCFrame, InstanceId)> {
    let instance = world.get(attachment)?;
    if instance.class() != ClassName::Attachment {
        return None;
    }
    let part = instance.parent()?;
    let part_frame = LuaCFrame::of_instance(world.get(part)?)?;
    Some((part_frame * LuaCFrame::of_instance(instance)?, part))
}

/// The pivot frame of a Mechanism with no Pivot. A Hinge turns like a door
/// around the left edge (-X side) of its part (a Model's PrimaryPart),
/// upright; a Model with no PrimaryPart turns around its pivot's up axis.
/// A Slide slides from its parent's pivot toward the front (-Z).
fn default_pivot(world: &World, parent: InstanceId, motion: Motion) -> Option<LuaCFrame> {
    let upright = LuaCFrame::new(
        Vec3::ZERO,
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    );
    match motion {
        Motion::Hinge => {
            let edge_of = |part: InstanceId| {
                let instance = world.get(part)?;
                let frame = LuaCFrame::of_instance(instance)?;
                let size = instance.property("Size").and_then(Value::as_vector3)?;
                Some(frame * LuaCFrame::new(Vec3::new(-size.x / 2.0, 0.0, 0.0), Quat::IDENTITY))
            };
            let part = if is_part(world, parent) {
                Some(parent)
            } else {
                primary_part(world, parent)
            };
            let frame = match part.and_then(edge_of) {
                Some(edge) => edge,
                None => system::pivot(world, parent)?,
            };
            Some(frame * upright)
        }
        Motion::Slide => {
            let front = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            Some(system::pivot(world, parent)? * LuaCFrame::new(Vec3::ZERO, front))
        }
    }
}

/// A Model's PrimaryPart, if it's a part inside it.
fn primary_part(world: &World, model: InstanceId) -> Option<InstanceId> {
    world
        .get(model)?
        .property("PrimaryPart")
        .and_then(Value::as_instance)
        .filter(|&id| is_part(world, id) && world.is_descendant_of(id, model))
}

/// The part a Mechanism's own prompt goes in.
fn prompt_part(world: &World, parent: InstanceId) -> Option<InstanceId> {
    if is_part(world, parent) {
        return Some(parent);
    }
    primary_part(world, parent).or_else(|| moved_parts(world, parent).into_iter().next())
}

/// Eases progress in and out.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The progress at which [`ease`] gives `openness`.
fn progress_at(openness: f32) -> f32 {
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if ease(middle) < openness {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

impl Run {
    /// A run for `key`, with the parts placed `openness` open (its
    /// Openness: 0 unless the editor left it open).
    fn start(world: &World, key: RunKey, openness: f32, open_amount: f32) -> Option<Self> {
        let parts = moved_parts(world, key.parent);
        let progress = if openness <= 0.0 {
            0.0
        } else if openness >= 1.0 {
            1.0
        } else {
            progress_at(openness)
        };
        let placed = key.motion.at(ease(progress) * open_amount);
        let (pivot, follows_pivot) = match key.pivot.and_then(|a| attachment_frame(world, a)) {
            // On a part that stays, the pivot is where its Attachment is; on
            // one that moves, it moved with it.
            Some((frame, on)) if !parts.contains(&on) => (frame, true),
            Some((frame, _)) => (frame * placed.inverse(), false),
            None => (
                default_pivot(world, key.parent, key.motion)? * placed.inverse(),
                false,
            ),
        };
        let to_pivot = (pivot * placed).inverse();
        let parts = parts
            .into_iter()
            .filter_map(|id| {
                let frame = LuaCFrame::of_instance(world.get(id)?)?;
                Some((id, to_pivot * frame))
            })
            .collect();
        Some(Self {
            key,
            pivot,
            follows_pivot,
            parts,
            progress,
            written: Some((pivot, ease(progress) * open_amount)),
            open_since: None,
        })
    }

    /// Puts the parts where `progress` and `open_amount` say, if that's
    /// changed since the last write.
    fn write(&mut self, world: &mut World, motion: Motion, open_amount: f32) -> bool {
        if self.follows_pivot
            && let Some((frame, _)) = self.key.pivot.and_then(|a| attachment_frame(world, a))
        {
            self.pivot = frame;
        }
        let amount = ease(self.progress) * open_amount;
        if self.written == Some((self.pivot, amount)) {
            return false;
        }
        let moved = self.pivot * motion.at(amount);
        for &(part, offset) in &self.parts {
            let _ = (moved * offset).write_to(world, part);
        }
        self.written = Some((self.pivot, amount));
        true
    }
}

/// Moves every Mechanism in a world toward open or closed as the server's
/// step does, at the time it's given: for tests that run the world's
/// other systems on a clock of their own (a transit line's buses).
#[cfg(test)]
pub(crate) fn mover() -> impl FnMut(&mut World, f64) {
    let mut state = State::default();
    move |world, now| state.step(world, now)
}

impl State {
    /// The server's step: every Mechanism moves toward open or closed.
    fn step(&mut self, world: &mut World, now: f64) {
        let dt = self
            .last_step
            .map_or(0.0, |last| (now - last).clamp(0.0, MAX_STEP));
        self.last_step = Some(now);
        let ids = mechanisms(world);
        self.runs.retain(|id, _| ids.contains(id));
        for &id in &ids {
            self.step_one(world, id, now, dt);
        }
        // Those that open by themselves as a player walks up, measured
        // from the parts they move.
        let near: Vec<InstanceId> = ids
            .into_iter()
            .filter(|&id| world.get(id).is_some_and(crate::doors::opens_near))
            .collect();
        self.approach.keep(&near);
        for id in near {
            let Some(parent) = world.get(id).and_then(|m| m.parent()) else {
                continue;
            };
            let points: Vec<axcenity_core::Vector3> = moved_parts(world, parent)
                .into_iter()
                .filter_map(|part| world.get(part)?.property("Position")?.as_vector3())
                .collect();
            self.approach.step(world, id, &points, now);
        }
    }

    fn step_one(&mut self, world: &mut World, id: InstanceId, now: f64, dt: f64) {
        let Some(settings) = Settings::of(world, id) else {
            return;
        };
        let Some(parent) = world.get(id).and_then(|m| m.parent()) else {
            self.runs.remove(&id);
            return;
        };
        let key = RunKey {
            parent,
            pivot: settings.pivot,
            motion: settings.motion,
        };
        if self.runs.get(&id).is_none_or(|run| run.key != key) {
            // Changed while moving: the old run puts its parts back closed
            // first, so the new one starts from the closed pose.
            if let Some(mut old) = self.runs.remove(&id) {
                old.progress = 0.0;
                old.write(world, old.key.motion, settings.open_amount);
            }
            let openness = world
                .get(id)
                .and_then(|m| m.property("Openness"))
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(0.0) as f32;
            let Some(run) = Run::start(world, key, openness, settings.open_amount) else {
                return;
            };
            self.runs.insert(id, run);
            // One that opens as players walk up has no prompt.
            let near = world.get(id).is_some_and(crate::doors::opens_near);
            if settings.interactive && settings.prompt.is_none() && !near {
                make_prompt(world, id, parent, &settings);
            }
        }
        let Some(run) = self.runs.get_mut(&id) else {
            return;
        };
        let target = if settings.open { 1.0 } else { 0.0 };
        if settings.powered && run.progress != target {
            let step = if settings.open_time > 0.0 {
                (dt / settings.open_time) as f32
            } else {
                1.0
            };
            run.progress = if target > run.progress {
                (run.progress + step).min(target)
            } else {
                (run.progress - step).max(target)
            };
        }
        if run.write(world, settings.motion, settings.open_amount) {
            let openness = f64::from(ease(run.progress));
            let _ = world.set_property(id, "Openness", Value::Number(openness));
        }
        // AutoCloseDelay counts from when it's all the way open.
        if settings.open && run.progress >= 1.0 && settings.auto_close > 0.0 {
            let since = *run.open_since.get_or_insert(now);
            if now - since + system::TOLERANCE_SECONDS >= settings.auto_close {
                run.open_since = None;
                let _ = world.set_property(id, "IsOpen", Value::Bool(false));
            }
        } else {
            run.open_since = None;
        }
        // Its own prompt says what using it does now.
        if let Some(prompt) = settings.prompt {
            update_prompt(world, prompt, &settings);
        }
    }

    /// Serves players' toggles on the server.
    fn serve_requests(&mut self, world: &mut World) {
        for (player, id) in std::mem::take(&mut self.requests) {
            if let Err(Some(why)) = serve(world, id, player) {
                self.denied.push((id, player, why));
            }
        }
    }

    /// The events `side` hasn't fired yet for what it sees now.
    fn changes(
        &mut self,
        world: &World,
        side: Side,
    ) -> Vec<(InstanceId, &'static str, &'static str)> {
        let seen = &mut self.seen[side_index(side)];
        let ids = watched(world);
        seen.retain(|id, _| ids.contains(id));
        let mut events = Vec::new();
        for id in ids {
            let Some(m) = world.get(id) else { continue };
            let now = Seen {
                open: m.property("IsOpen") == Some(&Value::Bool(true)),
                locked: m.property("IsLocked") == Some(&Value::Bool(true)),
            };
            let Some(before) = seen.insert(id, now) else {
                continue;
            };
            if now.locked != before.locked {
                let state = if now.locked { "Locked" } else { "Unlocked" };
                events.push((id, "StateChanged", state));
            }
            if now.open != before.open {
                let (event, state) = if now.open {
                    ("Opened", "Open")
                } else {
                    ("Closed", "Closed")
                };
                events.push((id, event, ""));
                events.push((id, "StateChanged", state));
            }
        }
        events
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Server => 0,
        Side::Client => 1,
    }
}

/// Makes a Mechanism's own InteractPrompt, in its part.
fn make_prompt(world: &mut World, id: InstanceId, parent: InstanceId, settings: &Settings) {
    let Some(part) = prompt_part(world, parent) else {
        return;
    };
    let object = world
        .get(parent)
        .map(|p| p.name().to_owned())
        .unwrap_or_default();
    let Ok(prompt) = world.create(ClassName::ProximityPrompt) else {
        return;
    };
    let _ = world.set_name(prompt, PROMPT_NAME);
    let _ = world.set_property(
        prompt,
        "ActionText",
        Value::String(settings.action_text().to_owned()),
    );
    let _ = world.set_property(prompt, "ObjectText", Value::String(object));
    if world.set_parent(prompt, Some(part)).is_err() {
        let _ = world.destroy(prompt);
        return;
    }
    let _ = world.set_property(id, "Prompt", Value::Instance(Some(prompt)));
}

/// Keeps its own prompt's text in step with the state.
fn update_prompt(world: &mut World, prompt: InstanceId, settings: &Settings) {
    let Some(instance) = world.get(prompt) else {
        return;
    };
    if instance.name() != PROMPT_NAME {
        return;
    }
    let text = Value::String(settings.action_text().to_owned());
    if instance.property("ActionText") != Some(&text) {
        let _ = world.set_property(prompt, "ActionText", text);
    }
    let enabled = Value::Bool(settings.interactive);
    if world.get(prompt).and_then(|p| p.property("Enabled")) != Some(&enabled) {
        let _ = world.set_property(prompt, "Enabled", enabled);
    }
}

/// The Mechanism whose prompt `prompt` is, if it's Interactive.
fn mechanism_of_prompt(world: &World, prompt: InstanceId) -> Option<InstanceId> {
    mechanisms(world).into_iter().find(|&id| {
        world.get(id).is_some_and(|m| {
            m.property("Prompt") == Some(&Value::Instance(Some(prompt)))
                && m.property("Interactive") == Some(&Value::Bool(true))
        })
    })
}

/// Whether `player` holds one of `item`: in an item container of theirs or
/// their character's, or as a Tool of that name (carried or in hand).
pub fn has_key(world: &World, player: InstanceId, item: &str) -> bool {
    let item = item.trim();
    if item.is_empty() {
        return false;
    }
    let character = world
        .get(player)
        .and_then(|p| p.property("Character"))
        .and_then(Value::as_instance)
        .filter(|&id| world.contains(id));
    let holders = std::iter::once(player).chain(character);
    holders
        .flat_map(|holder| world.descendants_iter(holder).collect::<Vec<_>>())
        .any(|id| match world.get(id).map(|i| i.class()) {
            Some(ClassName::ItemContainer) => items::count(world, id, item) > 0,
            Some(ClassName::Tool) => world.get(id).is_some_and(|tool| tool.name() == item),
            _ => false,
        })
}

/// Whether `player`'s character is near enough `prompt` to have used it.
/// A player with no character, or a prompt not in the world, is let
/// through: there's nothing to measure.
fn in_reach(world: &World, player: InstanceId, prompt: Option<InstanceId>) -> bool {
    let Some(prompt) = prompt.and_then(|id| world.get(id)) else {
        return true;
    };
    let reach = prompt
        .property("MaxActivationDistance")
        .and_then(Value::as_number)
        .unwrap_or(10.0) as f32
        + REACH_SLACK;
    let at = prompt.parent().and_then(|parent| {
        let instance = world.get(parent)?;
        match instance.class() {
            ClassName::Attachment => attachment_frame(world, parent).map(|(f, _)| f.position),
            _ => LuaCFrame::of_instance(instance).map(|f| f.position),
        }
    });
    let character = world
        .get(player)
        .and_then(|p| p.property("Character"))
        .and_then(Value::as_instance)
        .and_then(|id| system::pivot(world, id));
    match (at, character) {
        (Some(at), Some(character)) => at.distance(character.position) <= reach,
        _ => true,
    }
}

/// A player's toggle, on the server. `Err(Some(why))` is a refusal to
/// tell them about; `Err(None)` one that isn't (it's gone, or not for
/// players).
fn serve(
    world: &mut World,
    id: InstanceId,
    player: InstanceId,
) -> Result<(), Option<&'static str>> {
    if world.get(id).map(|m| m.class()) != Some(ClassName::Mechanism) {
        return Err(None);
    }
    let settings = Settings::of(world, id).ok_or(None)?;
    if !settings.interactive || !in_reach(world, player, settings.prompt) {
        return Err(None);
    }
    if settings.locked {
        if !has_key(world, player, &settings.key_item) {
            return Err(Some(LOCKED));
        }
        let _ = world.set_property(id, "IsLocked", Value::Bool(false));
        // Unlocking with the key opens it too, unless it needs power.
        if settings.powered && !settings.open {
            let _ = world.set_property(id, "IsOpen", Value::Bool(true));
        }
        return Ok(());
    }
    if !settings.powered {
        return Err(Some(NO_POWER));
    }
    let _ = world.set_property(id, "IsOpen", Value::Bool(!settings.open));
    Ok(())
}

/// Queues `Denied` on the server for `id` (a Mechanism, or a door that
/// shares its events), with the Player and why ([`LOCKED`] or
/// [`NO_POWER`]). For other systems that refuse a player's toggle.
pub fn deny(runtime: &ScriptRuntime, id: InstanceId, player: InstanceId, why: &'static str) {
    if let Some(system) = runtime.system::<MechanismSystem>() {
        system.state.0.borrow_mut().denied.push((id, player, why));
    }
}

impl GameSystem for MechanismSystem {
    fn added(&self, lua: &Lua) {
        lua.set_app_data(self.state.clone());
    }

    /// Forgets every run, so each starts again from where its parts are
    /// put back (Play again restores them, closed or as they started).
    fn start_over(&self, runtime: &ScriptRuntime, _world: &mut World) {
        if runtime.is_client_only() {
            return;
        }
        let mut state = self.state.0.borrow_mut();
        state.runs.clear();
        state.requests.clear();
        state.denied.clear();
        state.approach = crate::doors::Approach::default();
    }

    fn methods(&self, lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
        methods(lua)
    }

    fn read_only(&self, class: ClassName, key: &str) -> Option<String> {
        (class == ClassName::Mechanism && key == "Openness").then(|| {
            "Mechanism.Openness is read-only: set IsOpen, or call Open or Close, and it moves \
             there over OpenTime"
                .to_owned()
        })
    }

    /// The server moves the parts; a device following a server leaves
    /// them to replication.
    fn step(&self, lua: &Lua) {
        if system::side(lua) != Side::Server || system::is_following(lua) {
            return;
        }
        let now = system::now(lua);
        let Ok(mut world) = world_mut(lua) else {
            return;
        };
        self.state.0.borrow_mut().step(&mut world, now);
    }

    /// A Mechanism's prompt was triggered on this device: toggle it on the
    /// server (this device's, or by asking the one it follows).
    fn prompt_triggered(
        &self,
        runtime: &mut ScriptRuntime,
        world: &mut World,
        prompt: InstanceId,
        _input: &PromptInput,
    ) {
        let Some(id) = mechanism_of_prompt(world, prompt) else {
            return;
        };
        let Some(player) = runtime.local_player() else {
            return;
        };
        if runtime.is_client_only() {
            runtime.run_on(Side::Client, world, |lua| {
                system::send_request(lua, TOGGLE_REQUEST, id, player, Vec::new());
            });
        } else {
            self.state.0.borrow_mut().requests.push((player, id));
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
        if name == TOGGLE_REQUEST {
            self.state.0.borrow_mut().requests.push((player, target));
        }
    }

    /// Serves toggles on the server, then fires each side's events for
    /// the changes it sees, and the server's `Denied`.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        let following = runtime.is_client_only();
        let (denied, changes) = {
            let mut state = self.state.0.borrow_mut();
            if !following {
                state.serve_requests(world);
            }
            let denied = std::mem::take(&mut state.denied);
            let changes = [Side::Server, Side::Client].map(|side| state.changes(world, side));
            (denied, changes)
        };
        let mut fired = false;
        if !denied.is_empty() && !following {
            fired = true;
            runtime.run_on(Side::Server, world, |lua| {
                for &(id, player, why) in &denied {
                    system::fire_instance_event(lua, id, "Denied", (LuaInstance(player), why));
                }
            });
            runtime.fire_change_rounds(world);
        }
        for (side, events) in [Side::Server, Side::Client].into_iter().zip(changes) {
            if events.is_empty() {
                continue;
            }
            fired = true;
            runtime.run_on(side, world, |lua| {
                for &(id, event, state) in &events {
                    if event == "StateChanged" {
                        system::fire_instance_event(lua, id, event, state);
                    } else {
                        system::fire_instance_event(lua, id, event, ());
                    }
                }
            });
            runtime.fire_change_rounds(world);
        }
        fired
    }
}

/// `Open`, `Close`, `Toggle`, `Lock` and `Unlock`, on Mechanisms and on
/// floor plan PlanOpenings (doors: always powered, and with no key). A
/// PlanOpening has no `Open` method: its `Open` property is how far its
/// door stands ajar, so scripts set `IsOpen` or call `Toggle`.
fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let mut all = Vec::new();
    for class in [ClassName::Mechanism, ClassName::PlanOpening] {
        all.extend(methods_of(lua, class)?);
    }
    Ok(all)
}

fn methods_of(
    lua: &Lua,
    class: ClassName,
) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let on_server = move |lua: &Lua, call: &str| -> mlua::Result<()> {
        if system::side(lua) == Side::Client {
            let what = match class {
                ClassName::PlanOpening => "opens and closes doors",
                _ => "moves mechanisms",
            };
            return Err(mlua::Error::runtime(format!(
                "{}:{call} can only be called from a Script: the server {what}",
                class.as_str()
            )));
        }
        Ok(())
    };
    /// Sets IsOpen if it can move; returns whether it's going there.
    fn go(lua: &Lua, id: InstanceId, open: bool) -> mlua::Result<bool> {
        let mut world = world_mut(lua)?;
        let settings = Settings::of(&world, id).ok_or_else(destroyed)?;
        if !settings.powered || (open && settings.locked) {
            return Ok(false);
        }
        if settings.open != open {
            world
                .set_property(id, "IsOpen", Value::Bool(open))
                .map_err(mlua::Error::runtime)?;
        }
        Ok(true)
    }
    fn lock(lua: &Lua, id: InstanceId, locked: bool) -> mlua::Result<()> {
        let mut world = world_mut(lua)?;
        world.get(id).ok_or_else(destroyed)?;
        world
            .set_property(id, "IsLocked", Value::Bool(locked))
            .map_err(mlua::Error::runtime)
    }
    let open = lua.create_function(move |lua, this: LuaInstance| {
        on_server(lua, "Open")?;
        go(lua, this.0, true)
    })?;
    let close = lua.create_function(move |lua, this: LuaInstance| {
        on_server(lua, "Close")?;
        go(lua, this.0, false)
    })?;
    let toggle = lua.create_function(move |lua, this: LuaInstance| {
        on_server(lua, "Toggle")?;
        let open = {
            let world = axcenity_script::lent_world(lua)?;
            Settings::of(&world, this.0).ok_or_else(destroyed)?.open
        };
        go(lua, this.0, !open)
    })?;
    let lock_fn = lua.create_function(move |lua, this: LuaInstance| {
        on_server(lua, "Lock")?;
        lock(lua, this.0, true)
    })?;
    let unlock = lua.create_function(move |lua, this: LuaInstance| {
        on_server(lua, "Unlock")?;
        lock(lua, this.0, false)
    })?;
    let mut methods = vec![
        (class, "Open", open),
        (class, "Close", close),
        (class, "Toggle", toggle),
        (class, "Lock", lock_fn),
        (class, "Unlock", unlock),
    ];
    if class == ClassName::PlanOpening {
        methods.retain(|(_, name, _)| *name != "Open");
    }
    Ok(methods)
}

/// Places a Mechanism's parts `openness` open (0 closed to 1 open) from
/// where they stand now (its Openness), and writes Openness and IsOpen
/// (open from half way): the editor's preview, outside Play. Because the
/// placed pose is its Openness, it starts that way in Play. `None` if it
/// isn't a Mechanism in something it can move.
pub fn place(world: &mut World, id: InstanceId, openness: f64) -> Option<()> {
    let mechanism = world.get(id)?;
    if mechanism.class() != ClassName::Mechanism {
        return None;
    }
    let settings = Settings::of(world, id)?;
    let now = mechanism
        .property("Openness")
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(0.0) as f32;
    let key = RunKey {
        parent: mechanism.parent()?,
        pivot: settings.pivot,
        motion: settings.motion,
    };
    let mut run = Run::start(world, key, now, settings.open_amount)?;
    if run.parts.is_empty() {
        return None;
    }
    let openness = openness.clamp(0.0, 1.0);
    run.progress = if openness <= 0.0 || openness >= 1.0 {
        openness as f32
    } else {
        progress_at(openness as f32)
    };
    run.write(world, settings.motion, settings.open_amount);
    world
        .set_property(id, "Openness", Value::Number(openness))
        .ok()?;
    world
        .set_property(id, "IsOpen", Value::Bool(openness >= 0.5))
        .ok()
}

/// The Mechanisms inside `root` (not `root` itself), outer ones before
/// those inside them: an assembly's moving pieces, for the editor's
/// assembly inspector.
pub fn inside(world: &World, root: InstanceId) -> Vec<InstanceId> {
    world.all_below(root, |class| class == ClassName::Mechanism)
}

/// The parts the Mechanism `id` moves: its part and what's welded to it,
/// or every part in its Model. Empty if it isn't in anything.
pub fn moved(world: &World, id: InstanceId) -> Vec<InstanceId> {
    world
        .get(id)
        .and_then(|m| m.parent())
        .map_or_else(Vec::new, |parent| moved_parts(world, parent))
}

/// What the editor calls a Mechanism: its own name, or what it's in
/// while it keeps the name Mechanism ("Door").
pub fn label(world: &World, id: InstanceId) -> String {
    let Some(mechanism) = world.get(id) else {
        return "Mechanism".to_owned();
    };
    if mechanism.name() != "Mechanism" {
        return mechanism.name().to_owned();
    }
    mechanism
        .parent()
        .and_then(|p| world.get(p))
        .map_or("Mechanism", |p| p.name())
        .to_owned()
}

/// Where a Mechanism's Pivot goes, from the editor's buttons: an edge of
/// the part it hinges on, or the way it slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PivotPlace {
    /// Hinged on the part's left (-X), right, top or bottom edge, so it
    /// swings toward its front (-Z) as it opens.
    LeftEdge,
    RightEdge,
    TopEdge,
    BottomEdge,
    /// Slides toward the part's front (-Z), back, left, right, up or down.
    Front,
    Back,
    Left,
    Right,
    Up,
    Down,
}

impl PivotPlace {
    /// The hinge edges, then the slide ways, as the editor lists them.
    pub const HINGE: [PivotPlace; 4] = [
        PivotPlace::LeftEdge,
        PivotPlace::RightEdge,
        PivotPlace::TopEdge,
        PivotPlace::BottomEdge,
    ];
    pub const SLIDE: [PivotPlace; 6] = [
        PivotPlace::Front,
        PivotPlace::Back,
        PivotPlace::Left,
        PivotPlace::Right,
        PivotPlace::Up,
        PivotPlace::Down,
    ];

    /// Its name in code, such as "LeftEdge", for passing it along.
    pub fn name(self) -> &'static str {
        match self {
            PivotPlace::LeftEdge => "LeftEdge",
            PivotPlace::RightEdge => "RightEdge",
            PivotPlace::TopEdge => "TopEdge",
            PivotPlace::BottomEdge => "BottomEdge",
            PivotPlace::Front => "Front",
            PivotPlace::Back => "Back",
            PivotPlace::Left => "Left",
            PivotPlace::Right => "Right",
            PivotPlace::Up => "Up",
            PivotPlace::Down => "Down",
        }
    }

    /// The place [`name`](Self::name) gives.
    pub fn named(name: &str) -> Option<Self> {
        Self::HINGE
            .into_iter()
            .chain(Self::SLIDE)
            .find(|place| place.name() == name)
    }

    /// The Attachment's Position (times the part's half size) and
    /// Orientation on the part: its X axis is the hinge's axis or the
    /// slide's way.
    fn on_part(self) -> ([f32; 3], [f32; 3]) {
        match self {
            PivotPlace::LeftEdge => ([-1.0, 0.0, 0.0], [0.0, 0.0, 90.0]),
            PivotPlace::RightEdge => ([1.0, 0.0, 0.0], [0.0, 0.0, -90.0]),
            PivotPlace::TopEdge => ([0.0, 1.0, 0.0], [0.0, 0.0, 0.0]),
            PivotPlace::BottomEdge => ([0.0, -1.0, 0.0], [0.0, 180.0, 0.0]),
            PivotPlace::Front => ([0.0; 3], [0.0, 90.0, 0.0]),
            PivotPlace::Back => ([0.0; 3], [0.0, -90.0, 0.0]),
            PivotPlace::Left => ([0.0; 3], [0.0, 180.0, 0.0]),
            PivotPlace::Right => ([0.0; 3], [0.0, 0.0, 0.0]),
            PivotPlace::Up => ([0.0; 3], [0.0, 0.0, 90.0]),
            PivotPlace::Down => ([0.0; 3], [0.0, 0.0, -90.0]),
        }
    }

    fn motion(self) -> &'static str {
        if PivotPlace::HINGE.contains(&self) {
            "Hinge"
        } else {
            "Slide"
        }
    }
}

/// Gives the Mechanism `id` a Pivot Attachment named "Pivot" at `place` on
/// the part it moves (a Model's PrimaryPart, else its first part), made or
/// moved, and sets its Motion to match. Put back closed first, so the
/// Attachment sits where the closed part is. Returns the Attachment.
pub fn set_pivot(world: &mut World, id: InstanceId, place: PivotPlace) -> Option<InstanceId> {
    let parent = world.get(id)?.parent()?;
    let part = prompt_part(world, parent)?;
    if world
        .get(id)?
        .property("Openness")
        .and_then(Value::as_number)
        .is_some_and(|n| n > 0.0)
    {
        place_closed(world, id);
    }
    let size = world.get(part)?.property("Size")?.as_vector3()?;
    let (at, turn) = place.on_part();
    let position = axcenity_core::Vector3::new(
        at[0] * size.x / 2.0,
        at[1] * size.y / 2.0,
        at[2] * size.z / 2.0,
    );
    let existing = world
        .get(id)?
        .property("Pivot")
        .and_then(Value::as_instance)
        .filter(|&a| {
            world
                .get(a)
                .is_some_and(|a| a.class() == ClassName::Attachment && a.parent() == Some(part))
        });
    let attachment = match existing {
        Some(attachment) => attachment,
        None => {
            let attachment = world.create(ClassName::Attachment).ok()?;
            world.set_name(attachment, "Pivot").ok()?;
            world.set_parent(attachment, Some(part)).ok()?;
            attachment
        }
    };
    let orientation = axcenity_core::Vector3::new(turn[0], turn[1], turn[2]);
    world
        .set_property(attachment, "Position", Value::Vector3(position))
        .ok()?;
    world
        .set_property(attachment, "Orientation", Value::Vector3(orientation))
        .ok()?;
    world
        .set_property(id, "Pivot", Value::Instance(Some(attachment)))
        .ok()?;
    let motion = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "MechanismMotion".to_owned(),
        item: place.motion().to_owned(),
    });
    world.set_property(id, "Motion", motion).ok()?;
    Some(attachment)
}

fn place_closed(world: &mut World, id: InstanceId) {
    let _ = place(world, id, 0.0);
}
