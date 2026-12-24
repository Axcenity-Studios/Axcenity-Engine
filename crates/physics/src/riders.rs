//! Characters riding parts that physics moves (advanced physics AP2a,
//! EA05-05): a character controller holds its parts still for physics
//! (anchored) and moves them itself, so a lift, a boat or a crate pushed
//! up into a character's feet would meet a body that never gives way and
//! stall there. While a character stands on such a part, the pairs
//! between its parts and that part's body make no contacts: the part
//! moves as physics says, and the controller carries the character with it
//! (`character`'s `Footing`).
//!
//! Nothing changes for a character that isn't riding: its colliders keep
//! the contact hooks their materials gave them, and a world without riders
//! pays one check a step.

use std::collections::{BTreeMap, HashSet};

use axcenity_core::InstanceId;
use rapier3d::prelude::{
    ActiveHooks, ColliderHandle, ContactModificationContext, PairFilterContext, PhysicsHooks,
    RigidBodyHandle, SolverFlags,
};

use crate::Body;
use crate::material::Weighted;

/// Who rides what, as the character controllers last said, and the
/// colliders that skip contacts for it.
#[derive(Debug, Default)]
pub(crate) struct Riders {
    /// Each ridden part and the parts of the characters standing on it,
    /// for the next frame's steps.
    wanted: Vec<(Vec<InstanceId>, InstanceId)>,
    /// A rider's collider and the body it doesn't touch.
    pairs: HashSet<(ColliderHandle, RigidBodyHandle)>,
    /// The colliders given the filter hook, to take it off again.
    flagged: Vec<ColliderHandle>,
    /// The riders of this frame's steps, kept for the loads they put on
    /// what they stand on (destruction D1).
    standing: Vec<(Vec<InstanceId>, InstanceId)>,
}

impl Riders {
    pub(crate) fn add(&mut self, wanted: Vec<(Vec<InstanceId>, InstanceId)>) {
        self.wanted.extend(wanted);
    }

    /// Works out the pairs from the bodies as synced, and gives each
    /// rider's collider the filter hook (and takes it off one no longer
    /// riding). Call after every sync, before stepping: the riders added
    /// are for this frame's steps, and the next frame's must be added again.
    pub(crate) fn apply(
        &mut self,
        parts: &BTreeMap<InstanceId, Body>,
        colliders: &mut rapier3d::prelude::ColliderSet,
    ) {
        self.standing.clear();
        if self.wanted.is_empty() && self.flagged.is_empty() {
            return;
        }
        self.pairs.clear();
        for (riders, ridden) in &self.wanted {
            let Some(ridden) = parts.get(ridden) else {
                continue;
            };
            for rider in riders {
                let Some(rider) = parts.get(rider) else {
                    continue;
                };
                // A character welded to what it stands on rides it anyway.
                if rider.body != ridden.body {
                    self.pairs.insert((rider.collider, ridden.body));
                }
            }
        }
        let now: HashSet<ColliderHandle> =
            self.pairs.iter().map(|&(collider, _)| collider).collect();
        for &collider in &self.flagged {
            if !now.contains(&collider)
                && let Some(collider) = colliders.get_mut(collider)
            {
                let hooks = collider.active_hooks() - ActiveHooks::FILTER_CONTACT_PAIRS;
                collider.set_active_hooks(hooks);
            }
        }
        for &collider in &now {
            if let Some(collider) = colliders.get_mut(collider) {
                let hooks = collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS;
                collider.set_active_hooks(hooks);
            }
        }
        self.flagged = now.into_iter().collect();
        self.standing = std::mem::take(&mut self.wanted);
    }

    /// Each part characters stand on in this frame's steps, with theirs.
    pub(crate) fn standing(&self) -> &[(Vec<InstanceId>, InstanceId)] {
        &self.standing
    }

    fn skips(&self, collider: ColliderHandle, body: Option<RigidBodyHandle>) -> bool {
        body.is_some_and(|body| self.pairs.contains(&(collider, body)))
    }
}

/// rapier's hooks for a step: the riders' contacts left out, heavy hits
/// going through what they break ([`Ploughs`](crate::ploughs::Ploughs)),
/// and materials' weights ([`Weighted`]).
pub(crate) struct Hooks<'a> {
    pub(crate) riders: &'a Riders,
    pub(crate) ploughs: &'a crate::ploughs::Ploughs,
    /// Ropes and the bodies at their ends, which they don't collide with.
    pub(crate) ropes: &'a crate::ropes::EndBodies,
    /// Jointed bodies that collide only away from their joint.
    pub(crate) apart: &'a crate::joints::Apart,
}

impl PhysicsHooks for Hooks<'_> {
    fn filter_contact_pair(&self, context: &PairFilterContext) -> Option<SolverFlags> {
        let skipped = self.riders.skips(context.collider1, context.rigid_body2)
            || self.riders.skips(context.collider2, context.rigid_body1);
        if skipped || self.ropes.skips(context) {
            return None;
        }
        // Something heavy going through a standing part it breaks keeps
        // its contacts, for the hit, but isn't pushed back by them.
        let (one, two) = (context.rigid_body1, context.rigid_body2);
        let through = self
            .ploughs
            .goes_through(context, context.collider1, one, two)
            || self
                .ploughs
                .goes_through(context, context.collider2, two, one);
        Some(if through {
            SolverFlags::empty()
        } else {
            SolverFlags::default()
        })
    }

    fn filter_intersection_pair(&self, _: &PairFilterContext) -> bool {
        true
    }

    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        Weighted.modify_solver_contacts(context);
        self.apart.modify(context);
    }
}
