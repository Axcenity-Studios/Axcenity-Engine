//! ProximityPrompts (Phase 44): which prompts show for the player
//! character, holding their action, and the events that fire.
//!
//! Each frame, after the input, [`Prompts::step`] finds the prompts in
//! reach (and in sight, with `RequiresLineOfSight`), picks the ones that
//! show by `Exclusivity`, follows the input map's actions on them, and
//! returns the events for the runtime to fire on both sides. Hosts draw
//! [`Prompts::shown`]. A press counts only on the frame its action goes
//! down while the prompt shows, so walking up with the key held does
//! nothing, and holding on after `Triggered` doesn't trigger again.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_assets::Assets;
use axcenity_core::input::InputMap;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::cframe::{from_vec3, to_vec3};
use crate::input::PromptInput;

/// A prompt showing this frame, for the host to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownPrompt {
    pub prompt: InstanceId,
    /// Where it is in the world: its part's middle, or its Attachment.
    pub position: Vector3,
    /// How far the hold is, 0 to 1. 1 once it's triggered, until let go.
    pub progress: f32,
    /// The key or button that uses it, such as `E` or `X`.
    pub key: String,
}

/// An event for the runtime to fire: on `instance`, with the Player when
/// `with_player`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fired {
    pub instance: InstanceId,
    pub event: &'static str,
    pub with_player: bool,
}

impl Fired {
    pub(crate) fn new(instance: InstanceId, event: &'static str) -> Self {
        Self {
            instance,
            event,
            with_player: true,
        }
    }

    pub(crate) fn bare(instance: InstanceId, event: &'static str) -> Self {
        Self {
            instance,
            event,
            with_player: false,
        }
    }
}

/// One showing prompt's hold.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    /// Seconds its action has been held, while a hold is under way.
    held: Option<f64>,
    /// True from `Triggered` until the action is let go.
    triggered: bool,
}

/// The prompts that show and what's held, kept between frames.
#[derive(Default)]
pub struct Prompts {
    holds: BTreeMap<InstanceId, Hold>,
    /// The actions held last frame, so a press is the frame one goes down.
    held: BTreeSet<String>,
    shown: Vec<ShownPrompt>,
    /// Whether the player's character sat in a seat last frame. The press
    /// of Interact that gets them out reaches the prompts after the
    /// character has stood up (characters step first), when the car's
    /// Drive prompt and its other seats' Sit prompts show again: that frame
    /// triggers nothing, or the same press would sit them straight back in
    /// (a passenger into the next seat).
    was_seated: bool,
}

/// Where the player character's middle is and what to leave out of
/// sight lines (the character), or the camera with no character.
pub(crate) struct Viewer {
    pub(crate) position: Vec3,
    pub(crate) skip: Vec<InstanceId>,
}

impl Viewer {
    pub(crate) fn find(world: &World, camera: Option<Vec3>) -> Option<Self> {
        Self::of(world, None, camera)
    }

    /// The viewer for `holder`, this device's player's character, or for
    /// the first player's character when it's `None` (a game with no
    /// Players). On a device that joined a game, the first Player is the
    /// host's, so the runtime passes its own player's character.
    pub(crate) fn of(
        world: &World,
        holder: Option<InstanceId>,
        camera: Option<Vec3>,
    ) -> Option<Self> {
        if let Some(holder) = holder
            .filter(|&id| world.contains(id))
            .or_else(|| axcenity_character::player_character(world))
            && let Some(middle) = body_middle(world, &axcenity_character::body_parts(world, holder))
        {
            return Some(Self {
                position: middle,
                skip: vec![holder],
            });
        }
        camera.map(|position| Self {
            position,
            skip: Vec::new(),
        })
    }
}

/// The middle of the box round `parts`, ignoring rotation.
fn body_middle(world: &World, parts: &[InstanceId]) -> Option<Vec3> {
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for &id in parts {
        let instance = world.get(id)?;
        let (Some(position), Some(size)) = (
            instance.property("Position").and_then(Value::as_vector3),
            instance.property("Size").and_then(Value::as_vector3),
        ) else {
            continue;
        };
        let (position, half) = (to_vec3(position), to_vec3(size).abs() * 0.5);
        if position.is_finite() && half.is_finite() {
            min = min.min(position - half);
            max = max.max(position + half);
        }
    }
    min.is_finite().then(|| (min + max) * 0.5)
}

fn number(world: &World, id: InstanceId, name: &str, default: f64) -> f64 {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(default)
}

fn text<'a>(world: &'a World, id: InstanceId, name: &str) -> &'a str {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn flag(world: &World, id: InstanceId, name: &str, default: bool) -> bool {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

/// The prompt's place and the part it's on: its parent part's middle, or
/// its parent Attachment's place in the world. `None` under anything else.
fn place(world: &World, prompt: InstanceId) -> Option<(Vec3, InstanceId)> {
    let parent = world.get(prompt)?.parent()?;
    let instance = world.get(parent)?;
    if instance.class().is_base_part() {
        let position = to_vec3(instance.property("Position")?.as_vector3()?);
        return Some((position, parent));
    }
    if instance.class() == ClassName::Attachment {
        let part = instance.parent()?;
        return Some((crate::attachment::world_position(world, parent)?, part));
    }
    None
}

/// True when nothing a query hits is between `from` and `to`, leaving
/// out `skip` (and what's inside them).
pub(crate) fn in_sight(
    world: &World,
    assets: &Assets,
    from: Vec3,
    to: Vec3,
    skip: &[InstanceId],
) -> bool {
    let toward = to - from;
    let length = toward.length();
    if length < 1e-3 {
        return true;
    }
    let hit = axcenity_physics::cast_ray_excluding(
        world,
        assets,
        from_vec3(from),
        from_vec3(toward),
        skip,
    );
    hit.is_none_or(|hit| hit.distance >= length - 1e-2)
}

/// The Seat or VehicleSeat a prompt is directly in, if it is: triggering
/// it sits the player's character there, with no script.
pub(crate) fn seat_of_prompt(world: &World, prompt: InstanceId) -> Option<InstanceId> {
    let parent = world.get(prompt)?.parent()?;
    world
        .get(parent)
        .filter(|seat| ClassName::is_seat(seat.class()))
        .map(|_| parent)
}

fn occupant(world: &World, seat: InstanceId) -> Option<InstanceId> {
    world
        .get(seat)?
        .property("Occupant")?
        .as_instance()
        .filter(|&id| world.contains(id))
}

/// Whether the character `holder` sits in a Seat or a VehicleSeat.
fn seated(world: &World, holder: InstanceId) -> bool {
    world
        .all_below(world.workspace(), ClassName::is_seat)
        .into_iter()
        .filter_map(|seat| occupant(world, seat))
        .any(|controller| world.get(controller).and_then(|c| c.parent()) == Some(holder))
}

/// A prompt in reach this frame.
struct Candidate {
    id: InstanceId,
    position: Vec3,
    distance: f32,
    action: String,
    exclusivity: String,
}

/// `Exclusivity`'s item: OnePerButton, OneGlobally or AlwaysShow.
fn exclusivity(world: &World, id: InstanceId) -> String {
    match world
        .get(id)
        .and_then(|instance| instance.property("Exclusivity"))
    {
        Some(Value::EnumItem(item)) => item.item.clone(),
        _ => "OnePerButton".to_owned(),
    }
}

/// The enabled prompts in the Workspace within reach (and in sight, when
/// they need it) of `viewer`, nearest first.
fn candidates(world: &World, assets: &Assets, viewer: &Viewer) -> Vec<Candidate> {
    // Someone seated sees no prompts: E gets them up (a driver out of the
    // car, a passenger out of their seat), not into another seat.
    if viewer.skip.iter().any(|&holder| seated(world, holder)) {
        return Vec::new();
    }
    let mut found: Vec<Candidate> = world
        .all_below(world.workspace(), |class| {
            class == ClassName::ProximityPrompt
        })
        .into_iter()
        .filter(|&id| flag(world, id, "Enabled", true))
        // A seat's prompt shows only while the seat is free.
        .filter(|&id| seat_of_prompt(world, id).is_none_or(|seat| occupant(world, seat).is_none()))
        .filter_map(|id| {
            let (position, part) = place(world, id)?;
            let distance = position.distance(viewer.position);
            let reach = number(world, id, "MaxActivationDistance", 10.0) as f32;
            if !distance.is_finite() || distance > reach {
                return None;
            }
            if flag(world, id, "RequiresLineOfSight", true) {
                let mut skip = viewer.skip.clone();
                skip.push(part);
                if !in_sight(world, assets, viewer.position, position, &skip) {
                    return None;
                }
            }
            Some(Candidate {
                id,
                position,
                distance,
                action: text(world, id, "Action").to_owned(),
                exclusivity: exclusivity(world, id),
            })
        })
        .collect();
    found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    found
}

/// The candidates that show: every AlwaysShow one, the nearest of the rest
/// if it's OneGlobally, and the nearest OnePerButton one for each action.
fn showing(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let nearest = candidates
        .iter()
        .find(|c| c.exclusivity != "AlwaysShow")
        .map(|c| c.id);
    let mut actions = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|c| match c.exclusivity.as_str() {
            "AlwaysShow" => true,
            "OneGlobally" => Some(c.id) == nearest,
            _ => actions.insert(c.action.clone()),
        })
        .collect()
}

impl Prompts {
    /// The prompts showing, as of the last step.
    pub fn shown(&self) -> &[ShownPrompt] {
        &self.shown
    }

    /// One frame of `seconds`: which prompts show, and what the input did
    /// to them. `holder` is this device's player's character (see
    /// [`Viewer::of`]); `camera` is where the view is, for a game with no
    /// character. Returns the events to fire, in order.
    pub fn step(
        &mut self,
        world: &World,
        assets: &Assets,
        input: &PromptInput,
        holder: Option<InstanceId>,
        camera: Option<Vec3>,
        seconds: f64,
    ) -> Vec<Fired> {
        let map = &input.map;
        let viewer = Viewer::of(world, holder, camera);
        let seated_now = viewer
            .as_ref()
            .is_some_and(|viewer| viewer.skip.iter().any(|&holder| seated(world, holder)));
        let just_out = self.was_seated && !seated_now;
        self.was_seated = seated_now;
        let showing = match viewer {
            Some(viewer) => showing(candidates(world, assets, &viewer)),
            None => Vec::new(),
        };
        let mut fired = Vec::new();

        // Prompts that stopped showing end their hold and hide.
        let ids: BTreeSet<InstanceId> = showing.iter().map(|c| c.id).collect();
        let gone: Vec<InstanceId> = self
            .holds
            .keys()
            .copied()
            .filter(|id| !ids.contains(id))
            .collect();
        for id in gone {
            let hold = self.holds.remove(&id).unwrap_or_default();
            if world.contains(id) {
                end_hold(id, hold, &mut fired);
                fired.push(Fired::bare(id, "PromptHidden"));
            }
        }

        let down: BTreeSet<String> = map
            .actions
            .iter()
            .filter(|action| map.is_pressed(&action.name, &input.game))
            .map(|action| action.name.clone())
            .collect();
        self.shown.clear();
        for candidate in showing {
            let id = candidate.id;
            let hold = self.holds.entry(id).or_insert_with(|| {
                fired.push(Fired::bare(id, "PromptShown"));
                Hold::default()
            });
            let duration = number(world, id, "HoldDuration", 0.0).max(0.0);
            let is_down = down.contains(&candidate.action);
            let pressed = is_down && !self.held.contains(&candidate.action) && !just_out;
            if is_down {
                if let Some(held) = &mut hold.held {
                    *held += seconds;
                } else if pressed && !hold.triggered {
                    if duration > 0.0 {
                        fired.push(Fired::new(id, "PromptButtonHoldBegan"));
                        hold.held = Some(0.0);
                    } else {
                        fired.push(Fired::new(id, "Triggered"));
                        hold.triggered = true;
                    }
                }
                if hold.held.is_some_and(|held| held >= duration) {
                    hold.held = None;
                    hold.triggered = true;
                    fired.push(Fired::new(id, "PromptButtonHoldEnded"));
                    fired.push(Fired::new(id, "Triggered"));
                }
            } else {
                end_hold(id, std::mem::take(hold), &mut fired);
            }
            let progress = match hold.held {
                _ if hold.triggered => 1.0,
                Some(held) if duration > 0.0 => (held / duration).clamp(0.0, 1.0) as f32,
                _ => 0.0,
            };
            self.shown.push(ShownPrompt {
                prompt: id,
                position: from_vec3(candidate.position),
                progress,
                key: label(map, &candidate.action, input.gamepad),
            });
        }
        self.held = down;
        fired
    }
}

/// The events for a hold or a trigger that ends: let go, or hidden.
fn end_hold(id: InstanceId, hold: Hold, fired: &mut Vec<Fired>) {
    if hold.held.is_some() {
        fired.push(Fired::new(id, "PromptButtonHoldEnded"));
    }
    if hold.triggered {
        fired.push(Fired::new(id, "TriggerEnded"));
    }
}

/// The key or button `action` shows, or the action's name if the map
/// hasn't got it.
fn label(map: &InputMap, action: &str, gamepad: bool) -> String {
    match map.action(action) {
        Some(action) => action.label(gamepad),
        None => action.to_owned(),
    }
}

/// The request a joined player's device sends its server for a prompt or
/// click detector event: the target is the Instance, the one argument the
/// event's name.
pub(crate) const PROMPT_REQUEST: &str = "Prompt.Event";

/// Whether `kind` is a [`PROMPT_REQUEST`], which the runtime serves
/// itself rather than a game system.
pub(crate) fn is_prompt_request(kind: &crate::MessageKind) -> bool {
    matches!(kind, crate::MessageKind::Request { name } if name == PROMPT_REQUEST)
}

/// How much farther than its reach a joined player may be when their
/// device's press reaches the server: they walked on while it travelled.
pub(crate) const REMOTE_SLACK: f32 = 6.0;

/// The prompt or click detector event a joined player's device asks the
/// server to fire on `target` for `player`, if the server agrees. Only a
/// prompt's or a detector's own events with the Player go; one that
/// starts something (a trigger, a hold, a click, a hover) needs the
/// target in the Workspace, a prompt `Enabled`, and the player's
/// character within its `MaxActivationDistance` (plus
/// [`REMOTE_SLACK`]), as the server sees it. Ends always go, so a hold
/// that began also ends.
pub(crate) fn remote_event(
    world: &World,
    target: InstanceId,
    event: &str,
    player: InstanceId,
) -> Option<Fired> {
    let class = world.get(target)?.class();
    let (event, starts): (&'static str, bool) = match (class, event) {
        (ClassName::ProximityPrompt, "Triggered") => ("Triggered", true),
        (ClassName::ProximityPrompt, "PromptButtonHoldBegan") => ("PromptButtonHoldBegan", true),
        (ClassName::ProximityPrompt, "PromptButtonHoldEnded") => ("PromptButtonHoldEnded", false),
        (ClassName::ProximityPrompt, "TriggerEnded") => ("TriggerEnded", false),
        (ClassName::ClickDetector, "MouseClick") => ("MouseClick", true),
        (ClassName::ClickDetector, "RightMouseClick") => ("RightMouseClick", true),
        (ClassName::ClickDetector, "MouseHoverEnter") => ("MouseHoverEnter", true),
        (ClassName::ClickDetector, "MouseHoverLeave") => ("MouseHoverLeave", false),
        _ => return None,
    };
    if starts && !in_remote_reach(world, target, class, player) {
        return None;
    }
    Some(Fired::new(target, event))
}

/// Whether `player`'s character is close enough to `target` to use it.
fn in_remote_reach(
    world: &World,
    target: InstanceId,
    class: ClassName,
    player: InstanceId,
) -> bool {
    if !world.is_descendant_of(target, world.workspace()) {
        return false;
    }
    let Some(character) = world
        .get(player)
        .and_then(|player| player.property("Character"))
        .and_then(Value::as_instance)
    else {
        return false;
    };
    let Some(middle) = body_middle(world, &axcenity_character::body_parts(world, character)) else {
        return false;
    };
    let found = if class == ClassName::ProximityPrompt {
        if !flag(world, target, "Enabled", true) {
            return false;
        }
        let reach = number(world, target, "MaxActivationDistance", 10.0) as f32;
        place(world, target).map(|(at, _)| (at, reach))
    } else {
        // A detector reaches from anywhere on its part.
        let reach = number(world, target, "MaxActivationDistance", 32.0) as f32;
        world
            .get(target)
            .and_then(|detector| detector.parent())
            .and_then(|part| {
                let part = world.get(part)?;
                let at = to_vec3(part.property("Position")?.as_vector3()?);
                let size = part.property("Size").and_then(Value::as_vector3);
                let half = size.map_or(0.0, |size| to_vec3(size).abs().length() * 0.5);
                Some((at, reach + half))
            })
    };
    found.is_some_and(|(at, reach)| middle.distance(at) <= reach + REMOTE_SLACK)
}
