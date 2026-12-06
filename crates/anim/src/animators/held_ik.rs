//! IKControls that reach for a held Tool (engine improvement E2).
//!
//! A Tool in hand is moved to the right hand after the Animators pose the
//! characters (`tools.place`, see `docs/architecture/frame-loop.md`). An
//! IKControl whose `Target` (or `Pole`) is inside a Tool, such as a
//! support hand on a pistol's `SupportGrip`, would reach for where the
//! Tool was last frame: 93 mm behind at walking speed. So while the host
//! asks for it ([`Animators::set_defer_held_ik`]), `update` leaves those
//! controls out and keeps the pose they start from. The host places the
//! Tools, then calls [`Animators::solve_held_ik`], which solves them
//! against where the Tools are now, poses the skin again, and moves the
//! parts that follow the pose (followers and sockets).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axcenity_assets::{Assets, LiveIdentity, Model, Pose, Rig};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::Vec3;

use super::{Animators, FaceFrame, skinned};
use crate::ik_control;

use crate::sockets;

/// An owner's IKControls waiting for the Tools to be placed, with what
/// its pose was made from.
pub(super) struct LateIk {
    pub owner: InstanceId,
    pub controls: Vec<InstanceId>,
    pub model: Arc<Model>,
    pub rig: Arc<Rig>,
    pub face: Option<FaceFrame>,
    pub worn: Option<Arc<LiveIdentity>>,
    /// The skeleton's pose with everything but these controls, before
    /// the skin was posed.
    pub pose: Pose,
    pub shape: Vec<Vec3>,
    /// The game's seconds this frame, which smoothing moves on by.
    pub dt: f64,
    /// The left hand's reach for a held Tool's support grip (E1).
    pub support: Option<super::hold::Support>,
}

/// Whether `control`'s `Target` or `Pole` is inside a Tool, so a held
/// one moves after the pose is made.
pub(super) fn reaches_into_tool(world: &World, control: InstanceId) -> bool {
    let Some(instance) = world.get(control) else {
        return false;
    };
    ["Target", "Pole"].into_iter().any(|property| {
        instance
            .property(property)
            .and_then(Value::as_instance)
            .is_some_and(|target| in_tool(world, target))
    })
}

fn in_tool(world: &World, id: InstanceId) -> bool {
    let mut at = Some(id);
    while let Some(id) = at {
        let Some(instance) = world.get(id) else {
            return false;
        };
        if instance.class() == ClassName::Tool {
            return true;
        }
        at = instance.parent();
    }
    false
}

impl Animators {
    /// On (the game's hosts), IKControls that reach into a Tool are solved
    /// by [`Self::solve_held_ik`] after the Tools are placed, not in
    /// [`Self::update`]. Off (the default), `update` solves every control.
    pub fn set_defer_held_ik(&mut self, on: bool) {
        self.defer_held_ik = on;
    }

    /// Solves the IKControls [`Self::update`] left for after the Tools
    /// were placed, against where the Tools are now, and poses those
    /// characters again (their followers and sockets too). Returns true if
    /// it posed any, so the caller can place the Tools again for a chain
    /// that moved the right hand.
    pub fn solve_held_ik(&mut self, world: &mut World, assets: &Assets) -> bool {
        let late = std::mem::take(&mut self.late);
        let mut posed = HashSet::new();
        for job in late {
            let LateIk {
                owner,
                controls,
                model,
                rig,
                face,
                worn,
                mut pose,
                mut shape,
                dt,
                support,
            } = job;
            let Some(mut running) = self.running.remove(&owner) else {
                continue;
            };
            let problems = ik_control::apply(
                world,
                owner,
                &rig,
                &mut pose,
                &controls,
                &mut running.late_ik,
                dt,
            );
            self.running.insert(owner, running);
            for problem in problems {
                self.report(problem);
            }
            if let Some(support) = support {
                super::hold::reach_support(world, owner, &rig, &mut pose, support);
            }
            let Some(made) = skinned(
                &model,
                &rig,
                face.as_ref(),
                &mut pose,
                &mut shape,
                worn.as_deref(),
            ) else {
                continue;
            };
            self.poses.insert(owner, Arc::new(made));
            self.local.insert(owner, (rig, pose, shape));
            posed.insert(owner);
        }
        if posed.is_empty() {
            return false;
        }
        // Their followers again, and then every socket on the parts posed.
        let leaders: Vec<InstanceId> = posed.iter().copied().collect();
        self.follow(world, assets, leaders, &mut posed);
        let again: HashMap<_, _> = self
            .local
            .iter()
            .filter(|(part, _)| posed.contains(part))
            .map(|(&part, local)| (part, local.clone()))
            .collect();
        sockets::place_sockets(world, &again);
        true
    }
}
