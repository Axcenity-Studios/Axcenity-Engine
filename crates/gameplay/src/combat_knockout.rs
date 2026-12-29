//! A knocked-out fighter falls down (`Fighter.FallWhenKnockedOut`,
//! 2026-12-29): a character with no Avatar used to stay standing at
//! Health 0, so a game needed a script that gave each fighter an Avatar
//! with `RagdollOnDeath` (the Hand Combat sample's `Fighters.server.lua`).
//!
//! It's off for a Fighter a script makes, so a game that handles its own
//! knockouts plays as before, and on for one Insert > Fighter or
//! PlayerSetup's `CharacterFighting` makes. A character with an Avatar
//! (the default character has one, its `RagdollOnDeath` off) falls as that
//! puts one down (`humanoid.rs` `falls_dead`); one without is put down
//! here, unless something already did: a ragdoll of its on, or its
//! controller's `Movement` dead.

use std::collections::BTreeSet;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};

/// The characters this has seen knocked out, so each goes down once.
#[derive(Default)]
pub(crate) struct Knockouts {
    seen: BTreeSet<InstanceId>,
}

impl Knockouts {
    /// Puts down each of `fighters`' characters (Fighter, character) that
    /// has just run out of Health. On the server (or a game on one
    /// device): the ragdoll's parts replicate.
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        assets: &Assets,
        fighters: &[(InstanceId, InstanceId)],
    ) {
        self.seen
            .retain(|holder| fighters.iter().any(|&(_, h)| h == *holder));
        for &(fighter, holder) in fighters {
            if self.seen.contains(&holder) || !knocked_out(world, holder) {
                continue;
            }
            self.seen.insert(holder);
            let wanted = world
                .get(fighter)
                .and_then(|f| f.property("FallWhenKnockedOut"))
                .and_then(Value::as_bool)
                == Some(true);
            let avatar = world.get(holder).is_some_and(|model| {
                model.children().iter().any(|&child| {
                    world
                        .get(child)
                        .is_some_and(|c| c.class() == ClassName::Humanoid)
                })
            });
            if wanted && !avatar && !crate::humanoid::already_down(world, holder) {
                crate::humanoid::fall_knocked_out(world, assets, holder);
            }
        }
    }
}

/// Whether `holder`'s Health has run out.
fn knocked_out(world: &World, holder: InstanceId) -> bool {
    world.get(holder).is_some_and(|model| {
        model.children().iter().any(|&child| {
            world.get(child).is_some_and(|c| {
                c.class() == ClassName::Health
                    && c.property("Health")
                        .and_then(Value::as_number)
                        .is_some_and(|n| n <= 0.0)
            })
        })
    })
}
