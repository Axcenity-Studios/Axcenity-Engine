//! Floor plan doors and windows that open in Play. A window opens when
//! it's a kind that opens in real life (a casement, awning, double-hung
//! or sliding `WindowType`, with a square top); fixed glass, circles and
//! free shapes stay shut. A PlanOpening's `IsOpen` isn't part
//! of its plan's signature, so opening a door doesn't make the plan again:
//! each device keeps a [`Rig`] of the door's parts, and [`Doors::swing`]
//! makes the door's blocks partway open each frame it moves and moves the
//! parts there. Every device runs the same steps from the same replicated
//! `IsOpen`, so every player sees the door move. The prompt players open
//! it with is a made part too (`DoorPrompt`, in its left jamb, saying
//! "Door" or "Window"); the `gameplay` crate's door system serves it.

use std::collections::HashMap;
use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::floor_plan::{Layout, OpeningKind, OpeningTop, Plan, WindowType, opening_blocks};
use crate::{orientation_from_rotation, vector3};

/// Seconds a door takes to open or close.
pub const DOOR_SECONDS: f64 = 0.8;

/// The name of a door's prompt.
pub const DOOR_PROMPT: &str = "DoorPrompt";

/// Properties of a PlanOpening that only move its door, so they're left
/// out of its plan's signature.
pub(crate) const MOVING: [&str; 3] = ["IsOpen", "IsLocked", "KeyItem"];

/// One door's made parts, and what they were made from.
pub(crate) struct Rig {
    plan: Arc<Plan>,
    layout: Arc<Layout>,
    /// Its parts, one for each of its blocks, in order.
    parts: Vec<InstanceId>,
    prompt: Option<InstanceId>,
    /// How far open it stands, from 0 to 1.
    shown: f32,
}

/// Every door's rig in one world.
#[derive(Default)]
pub(crate) struct Doors {
    rigs: HashMap<InstanceId, Rig>,
}

impl Doors {
    /// How far open the door `id` stands now, from 0 (shut) to 1 (open),
    /// if it has a rig.
    pub(crate) fn shown(&self, id: InstanceId) -> Option<f32> {
        self.rigs.get(&id).map(|rig| rig.shown)
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.rigs.remove(&id);
    }

    /// Keeps the door `id` that was just made as `parts` (and `prompt`),
    /// when it's a door that moves.
    pub(crate) fn rig(
        &mut self,
        id: InstanceId,
        plan: Arc<Plan>,
        layout: Arc<Layout>,
        parts: Vec<InstanceId>,
        prompt: Option<InstanceId>,
    ) {
        let Some(opening) = plan.openings.iter().find(|o| o.id == id) else {
            self.rigs.remove(&id);
            return;
        };
        if !moves(opening) {
            self.rigs.remove(&id);
            return;
        }
        let shown = opening.opened;
        self.rigs.insert(
            id,
            Rig {
                plan,
                layout,
                parts,
                prompt,
                shown,
            },
        );
    }

    /// Moves each door `seconds` on towards its `IsOpen`, and keeps its
    /// prompt saying what it does.
    pub(crate) fn swing(&mut self, world: &mut World, seconds: f64) {
        for (&id, rig) in &mut self.rigs {
            let Some(door) = world.get(id) else {
                continue;
            };
            let flag = |name| matches!(door.property(name), Some(Value::Bool(true)));
            let (opened, locked) = (flag("IsOpen"), flag("IsLocked"));
            let keyed = matches!(door.property("KeyItem"), Some(Value::String(key)) if !key.trim().is_empty());
            if let Some(prompt) = rig.prompt {
                let text = if locked && keyed {
                    "Unlock"
                } else if locked {
                    "Locked"
                } else if opened {
                    "Close"
                } else {
                    "Open"
                };
                if world.get(prompt).and_then(|p| p.property("ActionText"))
                    != Some(&Value::String(text.to_owned()))
                {
                    let _ = world.set_property(prompt, "ActionText", Value::String(text.into()));
                }
            }
            let target = if opened { 1.0 } else { 0.0 };
            if rig.shown == target {
                continue;
            }
            let step = (seconds.max(0.0) / DOOR_SECONDS).min(1.0) as f32;
            rig.shown = if target > rig.shown {
                (rig.shown + step).min(target)
            } else {
                (rig.shown - step).max(target)
            };
            let Some(mut opening) = rig.plan.openings.iter().find(|o| o.id == id).cloned() else {
                continue;
            };
            opening.opened = rig.shown;
            let blocks = rig
                .plan
                .place(opening_blocks(&rig.plan, &rig.layout, &opening));
            if blocks.len() != rig.parts.len() {
                continue;
            }
            for (block, &part) in blocks.iter().zip(&rig.parts) {
                // A part that broke away (no longer anchored, or taken out
                // of the door) is left where physics puts it.
                let attached = world.get(part).is_some_and(|p| {
                    p.parent() == Some(id) && p.property("Anchored") == Some(&Value::Bool(true))
                });
                if !attached {
                    continue;
                }
                for (name, value) in [
                    ("Position", Value::Vector3(vector3(block.center))),
                    (
                        "Orientation",
                        Value::Vector3(orientation_from_rotation(block.rotation)),
                    ),
                    ("Size", Value::Vector3(vector3(block.size))),
                ] {
                    let now = world.get(part).and_then(|p| p.property(name));
                    if !now.is_some_and(|now| close(now, &value)) {
                        let _ = world.set_property(part, name, value);
                    }
                }
            }
        }
    }
}

/// Whether `opening` is a door or window with something to move.
pub(crate) fn moves(opening: &crate::floor_plan::Opening) -> bool {
    if opening.model.is_some() {
        return false;
    }
    match opening.kind {
        OpeningKind::Door => opening.leaves > 0 || opening.operation.rises(),
        // Only a square-topped window has sashes: an arch's head, a circle
        // and a free shape are fixed lights.
        OpeningKind::Window => {
            opening.window != WindowType::Fixed
                && !matches!(opening.top, OpeningTop::Circle | OpeningTop::Free)
        }
        OpeningKind::Opening => false,
    }
}

/// Adds the prompt players open the door or window with to its first part
/// named Frame (its left jamb), when it's an
/// interactive one that moves and players open it with the prompt (one
/// that opens as they walk up has none: `gameplay::doors`).
pub(crate) fn add_prompt(
    world: &mut World,
    opening: &crate::floor_plan::Opening,
    parts: &[InstanceId],
) -> Option<InstanceId> {
    if !opening.interactive || opening.opens_near || !moves(opening) {
        return None;
    }
    let jamb = parts
        .iter()
        .copied()
        .find(|&part| world.get(part).is_some_and(|p| p.name() == "Frame"))?;
    let prompt = world.create(ClassName::ProximityPrompt).ok()?;
    let _ = world.set_name(prompt, DOOR_PROMPT);
    for (key, value) in [
        ("ActionText", Value::String("Open".to_owned())),
        (
            "ObjectText",
            Value::String(
                if opening.kind == OpeningKind::Window {
                    "Window"
                } else {
                    "Door"
                }
                .to_owned(),
            ),
        ),
        ("MaxActivationDistance", Value::Number(8.0)),
        // Its jamb is in the wall: from either room it's in reach.
        ("RequiresLineOfSight", Value::Bool(false)),
    ] {
        let _ = world.set_property(prompt, key, value);
    }
    if world.set_parent(prompt, Some(jamb)).is_err() {
        let _ = world.destroy(prompt);
        return None;
    }
    Some(prompt)
}

/// Whether two property values are the same, give or take rounding.
fn close(a: &Value, b: &Value) -> bool {
    let near = |a: &Vector3, b: &Vector3| {
        (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4 && (a.z - b.z).abs() < 1e-4
    };
    match (a, b) {
        (Value::Vector3(a), Value::Vector3(b)) => near(a, b),
        _ => a == b,
    }
}
