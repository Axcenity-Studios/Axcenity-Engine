//! Something much heavier going through a Progressive part that stands
//! (anchored): a truck through a fence. Its contacts with that part's
//! collider push nothing apart in the step that breaks it, so the truck
//! goes on through where the pieces give way, and what it hits still
//! breaks after the step from the same contacts
//! (`Physics::shatter_hit_parts`).
//!
//! Until 2026-12-21 the solver stopped the truck against each standing
//! part before the hit after the step let it go, and its speed was given
//! back but not the way it would have gone: a truck at 49 units a second
//! crept through a 19-part fence in about a quarter of a second (the
//! showcase's PC re-shoot).
//!
//! Only a hit that is sure to break what it touches goes through: one that
//! damages a piece past its `Strength` (which knocks it loose, supports
//! too) at a speed over its `Threshold`. Anything lighter or slower meets
//! the part as before.

use std::collections::HashMap;

use axcenity_core::{InstanceId, World};
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rapier3d::prelude::{
    ActiveHooks, ColliderHandle, ColliderSet, PairFilterContext, RigidBodyHandle, RigidBodySet,
};

use crate::{HEAVY_HIT_MOST, HEAVY_PUSH, Physics, mass};

/// How far past what breaks a part a hit must be to go through it: the
/// hook only sees the bodies' speeds before the step, the hit after it
/// their speeds at the touching point.
const SURE: f32 = 1.25;
/// How much further than its travel a hitter's reach goes (units).
const REACH_SLACK: f32 = 0.5;

/// What a standing Progressive part's collider takes to go through.
#[derive(Clone, Copy, Debug)]
struct Plough {
    /// The part's own mass (a piece's, once it broke).
    own: f32,
    /// The whole part's, before it broke.
    whole: f32,
    /// Its Fracture's `Threshold`, in units a second.
    threshold: f32,
    /// Its Fracture's `Strength`: the damage that knocks a piece loose.
    strength: f32,
}

/// The colliders of the standing Progressive parts, as last synced.
#[derive(Debug, Default)]
pub(crate) struct Ploughs {
    by_collider: HashMap<ColliderHandle, Plough>,
    /// Each part's own mass and its Fracture's `Strength`, kept so a sync
    /// doesn't work them out again every step.
    known: HashMap<InstanceId, (f32, f32)>,
    /// The colliders given the filter hook, to take it off again.
    flagged: Vec<ColliderHandle>,
}

impl Ploughs {
    /// True if what moves on `body`, from the bodies in `context`, goes
    /// through the standing part whose collider is `collider`.
    pub(crate) fn goes_through(
        &self,
        context: &PairFilterContext,
        collider: ColliderHandle,
        own: Option<RigidBodyHandle>,
        other: Option<RigidBodyHandle>,
    ) -> bool {
        let Some(plough) = self.by_collider.get(&collider) else {
            return false;
        };
        let body = |handle: Option<RigidBodyHandle>| handle.and_then(|h| context.bodies.get(h));
        // A piece let go in this frame's steps is pushed along as it is.
        if body(own).is_some_and(|own| own.is_dynamic()) {
            return false;
        }
        let Some(hitter) = body(other).filter(|hitter| hitter.is_dynamic()) else {
            return false;
        };
        let mass = hitter.mass();
        if plough.own <= 0.0 || mass < HEAVY_PUSH * plough.whole.max(plough.own) {
            return false;
        }
        let own_velocity = body(own).map_or(Default::default(), |own| own.linvel());
        let speed = (hitter.linvel() - own_velocity).length();
        let heavier = (mass / plough.own).sqrt().clamp(1.0, HEAVY_HIT_MOST);
        speed * heavier > plough.threshold * SURE && speed * mass >= plough.strength * SURE
    }
}

impl Physics {
    /// Finds the standing Progressive parts again after a sync, and gives
    /// the filter hook to those something heavy and fast enough to go
    /// through them could reach in this step (see [`Ploughs`]). The rest
    /// keep their contacts as before: rapier doesn't reuse a hooked pair's
    /// contacts from the last step, which a stack resting on a wall needs.
    pub(crate) fn sync_ploughs(&mut self, world: &World) {
        let ploughs = &mut self.ploughs;
        ploughs.by_collider.clear();
        ploughs
            .known
            .retain(|part, _| self.breakables.contains_key(part));
        let mut standing = Vec::new();
        for (&part, breakable) in &self.breakables {
            if !breakable.progressive || breakable.threshold <= 0.0 {
                continue;
            }
            let Some(body) = self.parts.get(&part) else {
                continue;
            };
            if self
                .rapier
                .bodies
                .get(body.body)
                .is_none_or(|body| body.is_dynamic())
            {
                continue;
            }
            let state = self.progressive.get(&breakable.fracture);
            let &mut (own, strength) = ploughs.known.entry(part).or_insert_with(|| {
                let own = mass::Mass::of(world, &self.assets, part).map_or(0.0, |m| m.mass);
                let strength = crate::progressive::strength_of(world, breakable.fracture);
                (own, strength)
            });
            if own <= 0.0 {
                continue;
            }
            let plough = Plough {
                own,
                whole: state.map_or(own, |state| state.mass()).max(own),
                threshold: breakable.threshold,
                strength,
            };
            standing.push((body.collider, plough));
        }
        let hitters = hitters(&self.rapier.bodies, &self.rapier.colliders, &standing);
        let mut flagged = Vec::new();
        for (collider, plough) in standing {
            let Some(aabb) = self
                .rapier
                .colliders
                .get(collider)
                .map(|c| c.compute_aabb())
            else {
                continue;
            };
            let reached = hitters.iter().any(|hitter| {
                hitter.mass >= HEAVY_PUSH * plough.whole
                    && hitter.speed * (hitter.mass / plough.own).sqrt().clamp(1.0, HEAVY_HIT_MOST)
                        > plough.threshold * SURE
                    && hitter.reach.intersects(&aabb)
            });
            if reached {
                ploughs.by_collider.insert(collider, plough);
                flagged.push(collider);
            }
        }
        for &collider in &ploughs.flagged {
            if !ploughs.by_collider.contains_key(&collider) {
                set_flag(&mut self.rapier.colliders, collider, false);
            }
        }
        for &collider in &flagged {
            set_flag(&mut self.rapier.colliders, collider, true);
        }
        ploughs.flagged = flagged;
    }
}

/// A body that moves fast and could be heavy enough to go through a
/// standing part, and where it could reach in a step.
struct Hitter {
    mass: f32,
    speed: f32,
    reach: Aabb,
}

/// The awake dynamic bodies heavy and fast enough to go through at least
/// one of the `standing` parts.
fn hitters(
    bodies: &RigidBodySet,
    colliders: &ColliderSet,
    standing: &[(ColliderHandle, Plough)],
) -> Vec<Hitter> {
    let Some(lightest) = standing
        .iter()
        .map(|(_, plough)| plough.whole)
        .reduce(f32::min)
    else {
        return Vec::new();
    };
    let slowest = standing
        .iter()
        .map(|(_, plough)| plough.threshold * SURE / HEAVY_HIT_MOST)
        .fold(f32::INFINITY, f32::min);
    let step = crate::STEP_SECONDS as f32;
    bodies
        .iter()
        .filter(|(_, body)| body.is_dynamic() && !body.is_sleeping())
        .filter(|(_, body)| body.mass() >= HEAVY_PUSH * lightest)
        .filter(|(_, body)| body.linvel().length() > slowest)
        .filter_map(|(_, body)| {
            let speed = body.linvel().length();
            let reach = body
                .colliders()
                .iter()
                .filter_map(|&c| colliders.get(c))
                .map(|c| c.compute_aabb())
                .reduce(|a, b| a.merged(&b))?
                // Two steps' travel, and a little: the hook is given before
                // the step, which can speed the body up on the way.
                .loosened(speed * step * 2.0 + REACH_SLACK);
            Some(Hitter {
                mass: body.mass(),
                speed,
                reach,
            })
        })
        .collect()
}

/// Gives `collider` the filter hook, or takes it off, if it isn't so yet
/// (changing a collider marks it changed for rapier).
fn set_flag(colliders: &mut ColliderSet, collider: ColliderHandle, on: bool) {
    let Some(hooks) = colliders.get(collider).map(|c| c.active_hooks()) else {
        return;
    };
    if hooks.contains(ActiveHooks::FILTER_CONTACT_PAIRS) == on {
        return;
    }
    if let Some(collider) = colliders.get_mut(collider) {
        collider.set_active_hooks(if on {
            hooks | ActiveHooks::FILTER_CONTACT_PAIRS
        } else {
            hooks - ActiveHooks::FILTER_CONTACT_PAIRS
        });
    }
}
