//! The captions a host shows (`core::sound::captions`): what's heard from
//! where sounds are heard from, each frame after the sounds are played,
//! on the game's clock. Editor Play and the player share it.

use axcenity_assets::Assets;
use axcenity_core::sound::captions::{Captions, heard};
use axcenity_core::{Vector3, World};

/// Brings `captions` up to date with what's heard at `listener` in
/// `world`: playing Sounds' Captions and lines said with `PlayLipSync`
/// (their `*.lipsync.json` text), as the player's game UI settings allow.
pub fn hear_captions(captions: &mut Captions, world: &World, assets: &Assets, listener: Vector3) {
    let settings = world.ui_settings();
    let line_text = |path: &str| assets.lip_sync(path).ok().map(|line| line.text.clone());
    let heard = heard(world, listener, &settings, line_text);
    captions.update(&heard, world.game_clock());
}
