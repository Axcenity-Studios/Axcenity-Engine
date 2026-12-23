//! Play in a VR headset (VR play, VR7): what the game's frame does
//! differently while its player wears one.
//!
//! It is the same Play: the same session on a copy of the world, so Stop,
//! Properties, the Explorer and breakpoints keep working. The wearer's
//! head is the game's camera, their own steps and the controllers'
//! sticks move the character (`axcenity_vr_play`), and scripts see
//! `UserGameSettings.XRActive`. The headset itself, with its graphics
//! device and renderer, is the app's (`app/headset_play.rs`), and drawing
//! into it is the viewport's (`viewport/headset.rs`).

use std::collections::HashSet;

use axcenity_character::Standing;
use axcenity_script::XrSettings;
use axcenity_vr_play::Vr;

use super::Session;

/// The headset a frame is played in.
pub(super) struct Wearer<'a> {
    pub(super) vr: &'a mut Vr,
    /// How far the turn stick is over, right positive.
    pub(super) turn: f32,
}

impl Session {
    /// Tells the game's scripts whether it is played in a headset
    /// (`UserGameSettings.XRActive`), and how its wearer moves.
    pub fn set_headset(&mut self, settings: XrSettings, active: bool) {
        self.sim.scripts.set_xr(settings, active);
        if !active {
            self.head = None;
        }
    }

    /// The body the headset's wearer is: the character that takes input,
    /// unless scripts hold the camera or this is the server's view.
    pub fn wearer_standing(&self) -> Option<Standing> {
        if self.observing || self.game_camera.scripted.is_some() {
            return None;
        }
        self.sim.characters.standing(&self.sim.world)
    }

    /// [`wearer_standing`](Self::wearer_standing) where it's drawn this
    /// frame (`Sim::drawn_standing`), for the headset's eyes.
    pub fn drawn_wearer_standing(&self) -> Option<Standing> {
        self.wearer_standing()?;
        self.sim.drawn_standing()
    }

    /// The draw ids of the wearer's own body, which they don't see.
    pub fn wearer_parts(&self) -> HashSet<u64> {
        let world = &self.sim.world;
        self.wearer_standing()
            .and_then(|_| self.sim.characters.stepped_character(world))
            .map(|character| {
                axcenity_character::body_parts(world, character)
                    .into_iter()
                    .flat_map(axcenity_scene::item_ids)
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "headset_tests.rs"]
mod tests;
