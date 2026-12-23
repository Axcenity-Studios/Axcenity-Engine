//! How loud a Sound is heard at a place, for the editor's acoustics view
//! (Paul's building acoustics ask, 2026-12-23: a noise map an architect
//! can read). It's the game's own reckoning, so the map shows what Play
//! will sound like: the Sound's roll-off over the way it takes (straight,
//! or round through a doorway or window when that costs fewer walls,
//! [`crate::portals`]), the walls on that way ([`muffle`]) and its
//! `Volume`. No reverb or loudness of the file itself: 0 dB is the Sound
//! as loud as it plays next to it.

use axcenity_assets::Assets;
use axcenity_core::sound::{RollOff, emitter_position, muffle};
use axcenity_core::{InstanceId, Value, Vector3, World};

use crate::occlusion::{own_object, walls_on_the_way};
use crate::portals::{Legs, Portal, through_portals};

/// The quietest level it gives, in decibels: silence.
pub const SILENT_DB: f32 = -80.0;

/// Works out how loud one Sound is at many places, sharing the rays from
/// the Sound to each doorway and window between them.
#[derive(Debug, Default)]
pub struct Hearing {
    legs: Legs,
    sound: Option<InstanceId>,
}

impl Hearing {
    /// How loud `sound` is heard at `ear`, in decibels (0 next to it at
    /// `Volume` 1; [`SILENT_DB`] out of earshot), and the rays it cast.
    /// `portals` are the doorways and windows (`Occlusion::portals` or a
    /// [`crate::Portals`] of its own).
    pub fn level_at(
        &mut self,
        world: &World,
        assets: &Assets,
        portals: &[Portal],
        sound: InstanceId,
        ear: Vector3,
    ) -> (f32, usize) {
        if self.sound != Some(sound) {
            self.legs.clear();
            self.sound = Some(sound);
        }
        let Some(instance) = world.get(sound) else {
            return (SILENT_DB, 0);
        };
        let number = |name, default: f32| match instance.property(name) {
            Some(Value::Number(value)) if value.is_finite() => *value as f32,
            _ => default,
        };
        let (min, max) = (
            number("RollOffMinDistance", 10.0).max(0.0),
            number("RollOffMaxDistance", 150.0),
        );
        let volume = number("Volume", 1.0).max(0.0);
        let at = emitter_position(world, sound);
        let straight = length(at, ear);
        if !straight.is_finite() || straight >= max {
            return (SILENT_DB, 0);
        }
        let own: Vec<InstanceId> = own_object(world, sound).into_iter().collect();
        // From the Sound out, so the legs to the openings are shared by
        // every place it's heard at: walls count the same either way.
        let (direct, rays) = walls_on_the_way(world, assets, at, ear, &own, None);
        let (way, round) = through_portals(
            world,
            assets,
            portals,
            &mut self.legs,
            (at, ear),
            (&own, None),
            direct,
            max,
        );
        let distance = way.from.map_or(straight, |from| length(at, from));
        let gain = RollOff::of(instance).gain(distance, min, max) * muffle(way.walls).0 * volume;
        let level = if gain > 0.0 {
            (20.0 * gain.log10()).max(SILENT_DB)
        } else {
            SILENT_DB
        };
        (level, rays + round)
    }
}

fn length(a: Vector3, b: Vector3) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}
