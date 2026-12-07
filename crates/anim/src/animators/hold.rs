//! A Tool's hold pose (engine improvement E1).
//!
//! While a character holds a Tool, the Tool says how it's held:
//! - `HoldAnimation`, a clip played over the holder's own animation on the
//!   bones `HoldBones` names ("Arms": both arms from the shoulders to the
//!   fingertips; "UpperBody": the spine up, for a stance; "All"), so the
//!   arms, wrists and fingers take the Tool's grip whatever the body plays.
//!   It fades in and out over `HoldBlendTime`, eased in and out (no snap
//!   at either end), the fingers in the first 40% of it going in and the
//!   last 40% coming out: the Tool is in the hand from the first frame, so
//!   the fingers close round it before the arm has come up and stay closed
//!   till the arm is down (weapons grip finding 8: fingers passed through
//!   the pistol all through a linear 0.2 s blend).
//! - `SupportGrip`, an Attachment in the Tool (by default one named
//!   `SupportGrip`) that the left hand reaches for, by `SupportHand` (0 to
//!   1, eased over `HoldBlendTime`; a script sets 0 to take the hand off for
//!   a reload). In the game's hosts it's solved after the Tool is placed in
//!   the right hand (E2, [`super::held_ik`]), so it's on the Tool as drawn.
//!
//! The right hand is the Tool's `Grip`, as before: the Tool follows it.

use std::sync::Arc;

use axcenity_assets::{Assets, Pose, Rig};
use axcenity_core::{ClassName, InstanceId, Value, World};

use super::{Animators, Layer, Running, load_clip, phase_at};
use crate::ik_control;
use crate::ragdoll::{Side, bone_kind};

/// Where a Tool's hold has got to on one character.
#[derive(Default)]
pub(super) struct HoldRun {
    /// The Tool it's playing the hold of (kept while it fades out).
    tool: Option<InstanceId>,
    path: String,
    /// Seconds into the hold clip.
    time: f64,
    weight: f32,
    support: f32,
    /// The bones the hold moves, for the model and `HoldBones` it was
    /// found for.
    mask: Option<(u64, String, Arc<[bool]>)>,
    /// The bones below either hand (the fingers), for the model they were
    /// found for.
    fingers: Option<(u64, Arc<[bool]>)>,
}

/// How much faster the fingers blend than the arms: they take the first
/// (going in) or last (coming out) `1 / FINGER_LEAD` of the blend.
pub(super) const FINGER_LEAD: f32 = 2.5;

/// What a Tool's hold does this frame.
pub(super) struct Hold {
    /// Its clip over the arms (or what `HoldBones` says), if any.
    pub layer: Option<Layer>,
    /// The left hand's reach for the Tool's support grip, if any.
    pub support: Option<Support>,
}

/// The left hand reaching for an Attachment in a held Tool.
#[derive(Clone, Copy)]
pub(super) struct Support {
    pub grip: InstanceId,
    pub hand: usize,
    pub weight: f32,
    /// The Tool's `SupportGripTurns`: the hand also takes the grip's turn.
    pub turns: bool,
}

/// The Tool in the hand of the character `owner` is part of: the Tool
/// equipped in the Inventory of the nearest Model above it that has one.
pub(super) fn held_by(world: &World, owner: InstanceId) -> Option<InstanceId> {
    let mut at = world.get(owner)?.parent();
    while let Some(id) = at {
        let instance = world.get(id)?;
        if instance.class() == ClassName::Model
            && let Some(inventory) = axcenity_core::tool::inventory_in(world, id)
        {
            return axcenity_core::tool::equipped(world, inventory);
        }
        at = instance.parent();
    }
    None
}

fn text(world: &World, tool: InstanceId, property: &str) -> String {
    world
        .get(tool)
        .and_then(|tool| tool.property(property))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn number(world: &World, tool: InstanceId, property: &str, default: f64) -> f64 {
    world
        .get(tool)
        .and_then(|tool| tool.property(property))
        .and_then(Value::as_number)
        .filter(|value| value.is_finite())
        .unwrap_or(default)
}

/// The Attachment a Tool's left hand goes to: its `SupportGrip`, else an
/// Attachment in it named `SupportGrip`.
pub(super) fn support_grip(world: &World, tool: InstanceId) -> Option<InstanceId> {
    let set = world
        .get(tool)?
        .property("SupportGrip")
        .and_then(Value::as_instance)
        .filter(|&grip| {
            world
                .get(grip)
                .is_some_and(|grip| grip.class() == ClassName::Attachment)
        });
    set.or_else(|| {
        world.descendants_iter(tool).find(|&id| {
            world
                .get(id)
                .is_some_and(|a| a.class() == ClassName::Attachment && a.name() == "SupportGrip")
        })
    })
}

/// The left hand's bone in `rig`: `LeftHand`, `hand.L`, `Hand_L` and the
/// like.
pub(super) fn left_hand(rig: &Rig) -> Option<usize> {
    rig.bones
        .iter()
        .position(|bone| bone_kind(&bone.name) == ("hand".to_owned(), Some(Side::Left)))
}

/// The bones a hold moves, by `HoldBones`: "Arms" (each arm's top bone,
/// a shoulder or else the upper arm, and every bone below it), "UpperBody"
/// (the lowest spine bone and everything below it) or "All". A skeleton
/// without the bones named moves the arms; one without arms, nothing.
pub(super) fn mask(rig: &Rig, bones: &str) -> Arc<[bool]> {
    let count = rig.bones.len();
    if bones.eq_ignore_ascii_case("all") {
        return vec![true; count].into();
    }
    let depth = |mut bone: usize| {
        let mut depth = 0;
        while let Some(parent) = rig.bones[bone].parent {
            bone = parent;
            depth += 1;
        }
        depth
    };
    let shallowest = |wanted: &dyn Fn(&str, Option<Side>) -> bool| {
        (0..count)
            .filter(|&bone| {
                let (base, side) = bone_kind(&rig.bones[bone].name);
                wanted(&base, side)
            })
            .min_by_key(|&bone| depth(bone))
    };
    let mut tops = Vec::new();
    if bones.eq_ignore_ascii_case("upperbody") {
        tops.extend(shallowest(&|base, side| {
            side.is_none() && base.starts_with("spine")
        }));
    }
    if tops.is_empty() {
        for side in [Side::Left, Side::Right] {
            tops.extend(shallowest(&|base, s| {
                s == Some(side)
                    && matches!(
                        base,
                        "shoulder" | "clavicle" | "collar" | "upperarm" | "arm"
                    )
            }));
        }
    }
    let mut moved = vec![false; count];
    // Parents come before their children, so one pass marks each subtree.
    for bone in 0..count {
        moved[bone] =
            tops.contains(&bone) || rig.bones[bone].parent.is_some_and(|parent| moved[parent]);
    }
    moved.into()
}

/// The bones below either hand bone in `rig`: the fingers (and anything
/// else hung on the hands).
pub(super) fn below_hands(rig: &Rig) -> Arc<[bool]> {
    let hands: Vec<usize> = [Side::Left, Side::Right]
        .into_iter()
        .filter_map(|side| {
            rig.bones
                .iter()
                .position(|bone| bone_kind(&bone.name) == ("hand".to_owned(), Some(side)))
        })
        .collect();
    let mut below = vec![false; rig.bones.len()];
    // Parents come before their children, so one pass marks each subtree.
    for bone in 0..rig.bones.len() {
        below[bone] = rig.bones[bone]
            .parent
            .is_some_and(|parent| hands.contains(&parent) || below[parent]);
    }
    below.into()
}

/// Smoothstep: 0 to 1, eased in and out.
pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Eases `value` toward `wanted` at an even pace, over `blend` seconds
/// for the whole way.
fn ease(value: f32, wanted: f32, blend: f64, dt: f64) -> f32 {
    let step = if blend > 0.0 {
        (dt / blend) as f32
    } else {
        1.0
    };
    value + (wanted - value).clamp(-step, step)
}

impl Animators {
    /// Moves `owner`'s hold on by `dt` (game seconds): the Tool its
    /// character holds now, the hold clip's layer and the support hand.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tool_hold(
        &mut self,
        world: &World,
        assets: &Assets,
        running: &mut Running,
        owner: InstanceId,
        rig: &Rig,
        model_key: u64,
        dt: f64,
    ) -> Hold {
        let held = held_by(world, owner);
        let run = &mut running.hold;
        // Another Tool's hold fades out before this one's comes in.
        if run.tool.is_some() && run.tool != held && run.weight <= 0.0 && run.support <= 0.0 {
            *run = HoldRun::default();
        }
        if run.tool.is_none() {
            if let Some(tool) = held {
                run.tool = Some(tool);
                run.path = text(world, tool, "HoldAnimation");
                run.time = 0.0;
            } else {
                return Hold {
                    layer: None,
                    support: None,
                };
            }
        }
        let tool = run.tool.expect("set above");
        let holding = held == Some(tool) && world.get(tool).is_some();
        let blend = number(world, tool, "HoldBlendTime", 0.2).max(0.0);
        if holding {
            // A script may change the clip while it's held.
            let path = text(world, tool, "HoldAnimation");
            if path != run.path {
                run.path = path;
                run.time = 0.0;
            }
        }
        let wanted = if holding && !run.path.is_empty() {
            1.0
        } else {
            0.0
        };
        run.weight = ease(run.weight, wanted, blend, dt);
        let reach = if holding {
            number(world, tool, "SupportHand", 1.0).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        run.support = ease(run.support, reach, blend, dt);
        run.time += dt;

        let support = (run.support > 0.0)
            .then(|| support_grip(world, tool))
            .flatten()
            .zip(left_hand(rig))
            .map(|(grip, hand)| Support {
                grip,
                hand,
                weight: smooth(run.support),
                turns: world
                    .get(tool)
                    .and_then(|tool| tool.property("SupportGripTurns"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            });

        let layer = if run.weight > 0.0 && !run.path.is_empty() {
            let bones = text(world, tool, "HoldBones");
            let bones = if bones.is_empty() {
                "Arms".to_owned()
            } else {
                bones
            };
            let fresh = run
                .mask
                .as_ref()
                .is_some_and(|(key, named, _)| *key == model_key && *named == bones);
            if !fresh {
                run.mask = Some((model_key, bones.clone(), mask(rig, &bones)));
            }
            if run
                .fingers
                .as_ref()
                .is_none_or(|(key, _)| *key != model_key)
            {
                run.fingers = Some((model_key, below_hands(rig)));
            }
            let (path, time, progress) = (run.path.clone(), run.time, run.weight);
            let mask = run.mask.as_ref().map(|(_, _, mask)| Arc::clone(mask));
            let fingers = run
                .fingers
                .as_ref()
                .map(|(_, below)| (Arc::clone(below), smooth(progress * FINGER_LEAD)));
            self.hold_clip(world, assets, running, tool, &path, rig)
                .map(|clip| Layer {
                    source: tool,
                    phase: phase_at(time, clip.duration(), clip.looping()),
                    path,
                    clip,
                    weight: smooth(progress),
                    order: u64::MAX,
                    mask,
                    fingers,
                })
        } else {
            None
        };
        let hold = &running.hold;
        if !holding && hold.weight <= 0.0 && hold.support <= 0.0 {
            running.hold = HoldRun::default();
        }
        Hold { layer, support }
    }

    /// The hold clip at `path`, bound to `rig` once, reported once if it
    /// can't be read.
    fn hold_clip(
        &mut self,
        world: &World,
        assets: &Assets,
        running: &mut Running,
        tool: InstanceId,
        path: &str,
        rig: &Rig,
    ) -> Option<Arc<crate::Clip>> {
        if let Some(clip) = running.clips.get(path) {
            return clip.clone();
        }
        let clip = load_clip(assets, path)
            .and_then(|loaded| loaded.bind(Some(rig)))
            .map(Arc::new);
        let clip = match clip {
            Ok(clip) => Some(clip),
            Err(problem) => {
                let name = world.full_name(tool).unwrap_or_default();
                self.report(format!(
                    "The Tool `{name}` has the HoldAnimation `{path}`, which could not load: {problem}"
                ));
                None
            }
        };
        running.clips.insert(path.to_owned(), clip.clone());
        clip
    }
}

/// Puts the left hand of `owner`'s pose on the support grip, by its
/// weight: its wrist on the grip, and with `SupportGripTurns` on, turned
/// as the grip is (as a Transform IKControl's end is), so the palm lies
/// over the firing hand where the Tool says.
pub(super) fn reach_support(
    world: &World,
    owner: InstanceId,
    rig: &Rig,
    pose: &mut Pose,
    support: Support,
) {
    let Some(at) = ik_control::frame_of(world, support.grip) else {
        return;
    };
    ik_control::reach(
        world,
        owner,
        rig,
        pose,
        support.hand,
        (at.position, support.turns.then_some(at.rotation)),
        support.weight,
    );
}
