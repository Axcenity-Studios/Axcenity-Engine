//! What Play's character is made of, read before Play is pressed: once a
//! project opens, a thread puts the StarterCharacter together on a copy of
//! the world, applies its look, and loads every model it's made of (its
//! body, the clothes and hair the look picks), as a dedicated server does
//! as it starts (`load_starter_character_models`). Pressing Play read them
//! on the frame thread until 2026-12-30: the first frame of Play took 2.4
//! to 2.8 s in a release build in the cloud, in a forest project of 1,400
//! or 9,600 items alike, and 0.3 to 0.4 s with this. `Assets` is shared with Play, and a load already
//! under way is waited for rather than read again, so pressing Play before
//! the thread is done works as before, only waiting for what's left.

use super::*;

impl EditorApp {
    /// Starts reading the open project's character for Play.
    pub(super) fn warm_up_play(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        let folder = project.folder.clone();
        let world = self.world.clone();
        let assets = self.assets.clone();
        let spawned = std::thread::Builder::new()
            .name("play warm-up".into())
            .spawn(move || warm_up(&folder, world, &assets));
        match spawned {
            Ok(thread) => self.play_warm_up = Some(thread),
            Err(err) => log::warn!("couldn't start reading Play's character early: {err}"),
        }
    }
}

/// Loads the models of the character each player spawns as in `folder`'s
/// project: the StarterCharacter prefab's, or the built-in character's when
/// it names none, and gives their `MeshId`s. `world` is a copy to work on.
fn warm_up(folder: &Path, mut world: World, assets: &Assets) -> Vec<String> {
    let starter_player = world.starter_player();
    match axcenity_project::load_starter_character(folder, &mut world) {
        Ok(Some(_)) => {}
        // A character placed in the Workspace is drawn, so its models are
        // already loaded; else Play spawns the built-in one.
        Ok(None) => {
            let character = axcenity_character::rig::character(&mut world, Vector3::default(), "");
            if world
                .set_name(character, axcenity_core::STARTER_CHARACTER)
                .is_err()
                || world.set_parent(character, Some(starter_player)).is_err()
            {
                return Vec::new();
            }
        }
        // Play says why when it's pressed.
        Err(_) => return Vec::new(),
    }
    // Another project opened meanwhile: its own warm-up reads its models.
    if assets.folder().as_deref() != Some(folder) {
        return Vec::new();
    }
    let started = Instant::now();
    let models = axcenity_gameplay::description::load_starter_character_models(world, assets);
    log::info!(
        "Read the {} models of Play's character in {:.1} s",
        models.len(),
        started.elapsed().as_secs_f32()
    );
    models
}
