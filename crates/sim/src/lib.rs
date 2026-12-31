//! The engine's frame, as data (roadmap M1).
//!
//! Every host (the player, editor Play, the dedicated server, the game test
//! runner) runs one [`Schedule`]: an ordered table of named steps, each
//! marked with the hosts that run it. A step works on the [`Sim`] (the
//! world, scripts, physics, characters, agents and animators) and reaches
//! what differs per host (input, sound, network, drawing) through
//! [`HostIo`], so this crate stays free of the renderer and the window.
//! The order is written down in `docs/architecture/frame-loop.md`.

pub mod acoustics;
pub mod captions;
pub mod footsteps;
pub mod hearing;
mod host;
pub mod occlusion;
pub mod one_shots;
pub mod portals;
pub mod rain_surfaces;
pub mod rooms;
mod schedule;
mod steps;
pub mod weather_sounds;

#[cfg(test)]
mod blend_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod dedicated_tests;
#[cfg(test)]
mod following_tests;
#[cfg(test)]
mod footsteps_tests;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod hand_size_tests;
#[cfg(test)]
mod hearing_tests;
#[cfg(test)]
mod held_ik_tests;
#[cfg(test)]
mod material_acoustics_tests;
#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod outside_track_tests;
#[cfg(test)]
mod portals_tests;
#[cfg(test)]
mod rain_surfaces_tests;
#[cfg(test)]
mod rooms_tests;
#[cfg(test)]
mod socket_event_tests;

use axcenity_anim::Animators;
use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_core::memory::{MemoryBreakdown, MemoryUse};
use axcenity_core::{ClassName, Vector3, World};
use axcenity_nav::Agents;
use axcenity_physics::Physics;
use axcenity_script::ScriptRuntime;

pub use acoustics::{Acoustics, Outside, RoomReverb, Surroundings};
/// The [`ScriptRuntime`] every host runs: the scripting core with the
/// `gameplay` crate's systems added (roadmap L7). Hosts build theirs with
/// this, never `ScriptRuntime::new`, or scripts miss services such as
/// Debris.
pub use axcenity_gameplay::script_runtime;
pub use captions::hear_captions;
pub use footsteps::Footsteps;
pub use hearing::{Hearing, SILENT_DB};
pub use host::{FrameCtx, HostIo};
pub use occlusion::Occlusion;
pub use one_shots::hear_one_shots;
pub use portals::{Heard, Portal, Portals, SOUND_PORTAL};
pub use rain_surfaces::RainSurfaces;
pub use rooms::{PlanRoomSound, PlanRooms};
pub use schedule::{Hosts, Schedule, Stage, Step};
pub use weather_sounds::{Thunder, WeatherHeard, WeatherSounds};

/// The game's simulation: what the steps of a frame work on.
pub struct Sim {
    pub world: World,
    /// Runs the scripts, and keeps the ones paused by `task.wait`.
    pub scripts: ScriptRuntime,
    /// Simulates the unanchored parts.
    pub physics: Physics,
    /// Walks characters and owns the camera when one is present.
    pub characters: Controllers,
    /// Walks NavigationAgents along their paths.
    pub agents: Agents,
    /// Plays the Animators, posing skeletons and setting keyed properties.
    pub animators: Animators,
    /// The project's models and sounds.
    pub assets: Assets,
    /// The walls between each spatial Sound and the listener (roadmap
    /// G8); hosts with audio step it and pass it on.
    pub occlusion: Occlusion,
    /// The room round the listener, heard (`SoundService.AutoReverb`);
    /// hosts with audio step it and pass it on.
    pub acoustics: Acoustics,
    /// Characters' footstep sounds, found by the `footsteps` step; hosts
    /// play them with what scripts asked for ([`Sim::take_sound_actions`]).
    pub footsteps: Footsteps,
    /// What the weather sounds like at the listener; hosts with audio
    /// step it and call `GameAudio::set_weather`.
    pub weather_sounds: WeatherSounds,
    /// The world's Climate, moved on by the `climate` step.
    pub climate: axcenity_core::climate::ClimateSim,
}

/// The game's Animators: feet find the ground, IKControls that reach
/// into a held Tool are solved after the Tools are placed (E2), and
/// garments' cloth is made off the frame.
fn game_animators() -> Animators {
    let mut animators = Animators::with_ground(axcenity_character::foot_ground);
    animators.set_defer_held_ik(true);
    animators.set_cloth_made_in_background(true);
    animators
}

impl Sim {
    /// A simulation of `world` with nothing moving yet.
    pub fn new(mut world: World, scripts: ScriptRuntime, assets: Assets) -> Self {
        // A copy of a Collaborate edit world keeps edits; the game's are
        // never sent, so don't keep them.
        world.stop_recording_edits();
        // Agents and Humanoids walk on one navigation mesh (roadmap M13).
        let agents = Agents::default();
        axcenity_gameplay::share_nav_mesh(&scripts, agents.nav_mesh());
        Self {
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            characters: Controllers::default(),
            agents,
            animators: game_animators(),
            assets,
            occlusion: Occlusion::default(),
            acoustics: Acoustics::default(),
            footsteps: Footsteps::default(),
            weather_sounds: WeatherSounds::default(),
            climate: Default::default(),
        }
    }

    /// The sounds to play this frame: what scripts asked for, then the
    /// footsteps since the last call.
    pub fn take_sound_actions(&mut self) -> Vec<axcenity_core::sound::SoundAction> {
        let mut actions = self.scripts.take_sound_actions();
        actions.extend(self.footsteps.take_actions());
        actions
    }

    /// Starts afresh for a device that now follows a server (Phase 64):
    /// the server's world replaced this one, so physics, the characters,
    /// agents and Animators begin again on it.
    pub fn follow_server(&mut self) {
        self.physics = Physics::with_assets(self.assets.clone());
        self.characters = Controllers::default();
        self.footsteps = Footsteps::default();
        self.climate.reset();
        self.agents = Agents::default();
        axcenity_gameplay::share_nav_mesh(&self.scripts, self.agents.nav_mesh());
        self.animators = game_animators();
        self.animators.update(&mut self.world, &self.assets, 0.0);
    }

    /// The game's memory by kind (roadmap G7), for the profilers: Lua, the
    /// Instances by class, the asset caches and physics. Sounds are the
    /// host's (`GameAudio::memory`), so they're left at zero. Walks every
    /// Instance and cache, so hosts ask every few frames.
    pub fn memory(&self) -> MemoryBreakdown {
        let assets = self.assets.memory();
        let cache = |used: axcenity_assets::CacheUse| MemoryUse {
            count: used.count,
            bytes: used.bytes,
        };
        MemoryBreakdown {
            lua: self.scripts.used_memory(),
            instances: self.world.memory(),
            models: cache(assets.models),
            textures: cache(assets.textures),
            lighting: cache(assets.lighting),
            sounds: MemoryUse::default(),
            physics: self.physics.memory(),
        }
    }

    /// The moving parts to draw between physics steps this frame (roadmap
    /// G3), as far along as [`Physics::blend_alpha`] says: all of them,
    /// what the camera follows too. Hosts move the camera that follows
    /// something by as much as it's drawn from where it's stepped
    /// ([`camera_draw_offset`](Self::camera_draw_offset)), so it stays put
    /// on screen and the world moves past it smoothly. (Until 2026-12-20
    /// the followed body, and the car the player sat in, were drawn at
    /// their stepped poses under a camera on the stepped values, so the
    /// world went past in 60 Hz jumps: a frame that ran two steps or none
    /// showed as a stutter, which Paul saw driving the Desert truck.)
    pub fn blends(&self) -> Vec<axcenity_physics::Blend> {
        self.physics.blends(&[])
    }

    /// How far the camera's subject is drawn from where physics left it
    /// this frame (drawn minus stepped, in units): the player's character
    /// (and the car it sits in) under the host's own camera, or a Follow or
    /// Track camera's subject. Zero when it isn't moving between steps,
    /// or nothing is followed (a Scriptable camera, the fly camera). Add it
    /// to the camera that follows it before drawing.
    pub fn camera_draw_offset(&self) -> Vector3 {
        let world = &self.world;
        let followed = if self.scripts.camera_scripted() {
            // Only a Follow or Track camera follows; a Scriptable one is
            // wherever its script put it.
            self.scripts.camera_followed().and_then(|subject| {
                let instance = world.get(subject)?;
                // A controller or agent moves its parent's body.
                let class = instance.class();
                if class.is_character_controller() || class == ClassName::NavigationAgent {
                    instance.parent()
                } else {
                    Some(subject)
                }
            })
        } else {
            self.characters.stepped_character(world)
        };
        followed
            .map(|holder| axcenity_character::body_parts(world, holder))
            .and_then(|parts| {
                parts
                    .iter()
                    .find_map(|&part| self.physics.drawn_offset(part))
            })
            .unwrap_or_default()
    }

    /// Where the player's character stands as it's drawn this frame: its
    /// [`Standing`](axcenity_character::Standing) moved by
    /// [`camera_draw_offset`](Self::camera_draw_offset), for a headset's
    /// eyes, so a wearer driving a car sees it hold still around them.
    pub fn drawn_standing(&self) -> Option<axcenity_character::Standing> {
        let mut standing = self.characters.standing(&self.world)?;
        let by = self.camera_draw_offset();
        let feet = standing.feet;
        standing.feet = Vector3::new(feet.x + by.x, feet.y + by.y, feet.z + by.z);
        Some(standing)
    }

    /// True while a script is stopped at a breakpoint (editor Play only).
    fn paused(&self) -> bool {
        self.scripts.pause().is_some()
    }
}
