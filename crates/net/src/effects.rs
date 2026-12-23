//! Sounds and particle bursts server Scripts start, sent to players'
//! devices (production readiness P1.4). A Sound's properties replicate,
//! but `Sound:Play()` on a server that already had it `Playing` (a
//! dedicated server never hears a sound end, so its `Playing` stays true)
//! changed nothing a device could see, and one-shots (`PlayAt`, a
//! FirearmService shot) and `emitter:Emit(n)` aren't properties at all.
//! So a host sends what its Scripts asked for (`Message::Effects`, after
//! the frame's Instances), and each device plays it as its own.

use axcenity_core::sound::SoundAction;
use axcenity_core::{InstanceId, Vector3};
use axcenity_script::ServerEffects;
use serde::{Deserialize, Serialize};

/// The most sounds, and the most emits, one frame sends a player: a Script
/// that plays a thousand sounds a frame can't flood the link.
pub const MOST_EFFECTS: usize = 64;

/// A [`SoundAction`] on the wire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WireSound {
    Play {
        id: u64,
        sound_id: String,
        volume: f64,
        looped: bool,
    },
    Stop {
        id: u64,
    },
    PlayOnce {
        sound_id: String,
    },
    PlayAt {
        sound_id: String,
        position: [f32; 3],
        volume: f64,
        speed: f64,
        min_distance: f32,
        max_distance: f32,
        group: Option<u64>,
    },
}

impl WireSound {
    pub fn of(action: &SoundAction) -> WireSound {
        match action {
            SoundAction::Play {
                instance,
                sound_id,
                volume,
                looped,
            } => WireSound::Play {
                id: instance.to_bits(),
                sound_id: sound_id.clone(),
                volume: *volume,
                looped: *looped,
            },
            SoundAction::Stop(instance) => WireSound::Stop {
                id: instance.to_bits(),
            },
            SoundAction::PlayOnce { sound_id } => WireSound::PlayOnce {
                sound_id: sound_id.clone(),
            },
            SoundAction::PlayAt {
                sound_id,
                position,
                volume,
                speed,
                min_distance,
                max_distance,
                group,
                ..
            } => WireSound::PlayAt {
                sound_id: sound_id.clone(),
                position: [position.x, position.y, position.z],
                volume: *volume,
                speed: *speed,
                min_distance: *min_distance,
                max_distance: *max_distance,
                group: group.map(InstanceId::to_bits),
            },
        }
    }

    pub fn action(&self) -> SoundAction {
        match self {
            WireSound::Play {
                id,
                sound_id,
                volume,
                looped,
            } => SoundAction::Play {
                instance: InstanceId::from_bits(*id),
                sound_id: sound_id.clone(),
                volume: *volume,
                looped: *looped,
            },
            WireSound::Stop { id } => SoundAction::Stop(InstanceId::from_bits(*id)),
            WireSound::PlayOnce { sound_id } => SoundAction::PlayOnce {
                sound_id: sound_id.clone(),
            },
            WireSound::PlayAt {
                sound_id,
                position,
                volume,
                speed,
                min_distance,
                max_distance,
                group,
            } => SoundAction::PlayAt {
                sound_id: sound_id.clone(),
                position: Vector3::new(position[0], position[1], position[2]),
                volume: *volume,
                speed: *speed,
                min_distance: *min_distance,
                max_distance: *max_distance,
                group: group.map(InstanceId::from_bits),
                // Each device finds the walls between it and the sound.
                walls: 0.0,
                struck: None,
                reverb: None,
            },
        }
    }

    /// The Instance it's for, if it's a Sound's.
    fn instance(&self) -> Option<u64> {
        match self {
            WireSound::Play { id, .. } | WireSound::Stop { id } => Some(*id),
            WireSound::PlayOnce { .. } | WireSound::PlayAt { .. } => None,
        }
    }
}

/// What one player is sent of `effects`: the sounds and emits of the
/// Instances `has` says their device has (all the one-shots), at most
/// [`MOST_EFFECTS`] of each. Empty when there's nothing.
pub fn for_player(
    effects: &ServerEffects,
    has: impl Fn(InstanceId) -> bool,
) -> (Vec<WireSound>, Vec<(u64, u32)>) {
    let sounds = effects
        .sounds
        .iter()
        .map(WireSound::of)
        .filter(|sound| {
            sound
                .instance()
                .is_none_or(|id| has(InstanceId::from_bits(id)))
        })
        .take(MOST_EFFECTS)
        .collect();
    let emits = effects
        .emits
        .iter()
        .filter(|&&(emitter, _)| has(emitter))
        .map(|&(emitter, count)| (emitter.to_bits(), count))
        .take(MOST_EFFECTS)
        .collect();
    (sounds, emits)
}

/// What a device heard from its server, as its runtime takes it.
pub fn received(sounds: &[WireSound], emits: &[(u64, u32)]) -> ServerEffects {
    ServerEffects {
        sounds: sounds
            .iter()
            .take(MOST_EFFECTS)
            .map(WireSound::action)
            .collect(),
        emits: emits
            .iter()
            .take(MOST_EFFECTS)
            .map(|&(id, count)| (InstanceId::from_bits(id), count))
            .collect(),
    }
}
