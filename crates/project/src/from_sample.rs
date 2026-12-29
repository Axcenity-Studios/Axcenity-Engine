//! New projects from the engine's sample projects (`crates/samples/projects`,
//! or `samples/` in a package), for tools and tests that want a whole game
//! to start from, such as the Arena.
//!
//! A sample keeps its repository small by leaving out the default game
//! character, which is about 90 MB with the human base: its world's
//! `StarterPlayer.StarterCharacter` names [`DEFAULT_CHARACTER_PREFAB_PATH`]
//! and the prefab isn't there. [`add_missing_game_character`] writes it, as
//! New Project does, when a copy is made or a sample is opened, with any
//! other clothes the looks in its world wear (the combat sample's two
//! fighters' T-shirts).

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::path::{Path, PathBuf};

use crate::{DEFAULT_CHARACTER_PREFAB_PATH, MANIFEST_FILE, SaveError, WORLD_FILE};

/// What isn't copied from a sample, at its top: this computer's cache,
/// history and AutoRecover, and a Git repository.
const LEFT_OUT: [&str; 2] = [".axcenity", ".git"];

/// Makes a new project called `name` in a new folder inside `parent` from
/// the sample project in `sample`, and returns the folder. The manifest
/// gets the new name and this engine's version, and the default game
/// character is added when the sample leaves it out
/// ([`add_missing_game_character`]). Like [`crate::create_project_from`],
/// it fails rather than touch a folder that exists, and leaves nothing
/// behind when it fails.
pub fn create_project_from_sample(
    parent: &Path,
    name: &str,
    sample: &Path,
) -> Result<PathBuf, SaveError> {
    if !sample.join(MANIFEST_FILE).fs_is_file() {
        return Err(SaveError::new(sample)(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "it isn't a project",
        )));
    }
    let folder = crate::templates::make_project_folder(parent, name)?;
    let made = copy_tree(sample, &folder, true)
        .and_then(|()| rename(&folder, name))
        .and_then(|()| add_missing_game_character(&folder).map(|_| ()));
    if let Err(err) = made {
        let _ = fs::remove_dir_all(&folder);
        return Err(err);
    }
    Ok(folder)
}

/// Adds the default game character ([`crate::add_default_game_character`],
/// from the engine's character library when it's found) to the project in
/// `folder` when its world's `StarterPlayer.StarterCharacter` names
/// [`DEFAULT_CHARACTER_PREFAB_PATH`] and that prefab isn't there, and then
/// what the looks in its world wear ([`world_looks`]). True when the
/// character was added.
pub fn add_missing_game_character(folder: &Path) -> Result<bool, SaveError> {
    let world = fs::read_to_string(folder.join(WORLD_FILE)).unwrap_or_default();
    let world = serde_json::from_str::<serde_json::Value>(&world).unwrap_or_default();
    let starter = world["starter_player"]["properties"]["StarterCharacter"].as_str();
    let missing = starter == Some(DEFAULT_CHARACTER_PREFAB_PATH)
        && !folder.join(DEFAULT_CHARACTER_PREFAB_PATH).fs_is_file();
    let looks = world_looks(&world);
    if !missing && looks.is_empty() {
        return Ok(false);
    }
    let shipped = crate::shipped_character_library();
    if missing {
        crate::add_default_game_character(folder, shipped.as_deref())?;
    }
    if let Some(shipped) = shipped.as_deref()
        && !looks.is_empty()
    {
        let looks: Vec<_> = looks.iter().collect();
        crate::add_character_packages_for(folder, shipped, &looks)?;
    }
    Ok(missing)
}

/// The looks (HumanoidDescriptions, by their `Data`) anywhere in a saved
/// world, so a sample can keep a look for a script to put on
/// (`Humanoid:ApplyDescription`) whose clothes the default character
/// doesn't wear. One whose `Data` can't be read is left out.
fn world_looks(world: &serde_json::Value) -> Vec<axcenity_avatar::Description> {
    fn walk(node: &serde_json::Value, looks: &mut Vec<axcenity_avatar::Description>) {
        if node["class"] == "HumanoidDescription"
            && let Some(data) = node["properties"]["Data"].as_str()
            && let Ok(look) = axcenity_avatar::Description::from_json(data)
        {
            looks.push(look);
        }
        match node {
            serde_json::Value::Object(fields) => fields.values().for_each(|v| walk(v, looks)),
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, looks)),
            _ => {}
        }
    }
    let mut looks = Vec::new();
    walk(world, &mut looks);
    looks
}

/// Gives the manifest in `folder` the project's own name and engine record.
fn rename(folder: &Path, name: &str) -> Result<(), SaveError> {
    let path = folder.join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).map_err(SaveError::new(&path))?;
    let mut manifest: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        SaveError::new(&path)(std::io::Error::new(std::io::ErrorKind::InvalidData, err))
    })?;
    let engine = axcenity_release::Version::current().to_string();
    if let Some(object) = manifest.as_object_mut() {
        object.insert("name".into(), serde_json::Value::String(name.trim().into()));
        object.insert(
            "engine".into(),
            serde_json::json!({ "created_with": engine, "saved_with": engine }),
        );
    }
    let text = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    crate::write_through_temporary(&path, &text)
}

/// Copies everything in `from` into the folder `to`, which is there
/// already; at the top (`top`), [`LEFT_OUT`] stays behind.
fn copy_tree(from: &Path, to: &Path, top: bool) -> Result<(), SaveError> {
    for entry in fs::read_dir(from).map_err(SaveError::new(from))? {
        let entry = entry.map_err(SaveError::new(from))?;
        let name = entry.file_name();
        if top && LEFT_OUT.iter().any(|left| name == *left) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        if source.fs_is_dir() {
            fs::create_dir_all(&target).map_err(SaveError::new(&target))?;
            copy_tree(&source, &target, false)?;
        } else {
            fs::copy(&source, &target).map_err(SaveError::new(&target))?;
        }
    }
    Ok(())
}
