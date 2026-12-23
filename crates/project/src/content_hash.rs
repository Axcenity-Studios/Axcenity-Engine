//! A game's content hash (Axcenity Shield Phase 7): SHA-256 over the
//! scripts and data a game runs, as the folder it loads from holds them,
//! so a host and a joining player can say whether they run the same game.
//!
//! It covers every file a game file packs ([`crate::pack_game`]) whose
//! name ends in `.lua`, `.luau`, `.json` or `.css`: scripts, the world and
//! levels, the manifest, `shield.json`, strings, input, data tables,
//! animations, UI. A block script counts as the Lua it translates to, and
//! the manifest without `developer_console` (a build profile may set it),
//! so a project folder and the game Build Game makes of it have the same
//! hash. Media (textures, models, sounds, fonts, terrain data) is left out:
//! a build can leave texture sources out for their cooked copies, and
//! media is most of a game's bytes. So is the character library's JSON
//! (`assets/characters/`, version 2): a build lists only the skins and
//! items its characters use there.
//!
//! The hash is what the device says it loaded: a modified engine can send
//! the right one whatever it runs. It tells apart edited copies and other
//! builds, not a determined cheater (the server's own checks are for that).

use std::path::Path;

use axcenity_blocks_runtime::translate;
use sha2::{Digest, Sha256};

use crate::packed::{PackError, PackFile, block_lua_path, collect_runtime_files};
use crate::{is_block_script, read_block_script};

/// Raised when what the hash covers, or how, changes: a host and a player
/// with different versions never match.
pub const CONTENT_HASH_VERSION: u32 = 2;

/// The content hash of the game in `folder` (a project folder or an
/// unpacked game file), as 64 lowercase hex digits.
pub fn content_hash(folder: &Path) -> Result<String, PackError> {
    let mut files = Vec::new();
    collect_runtime_files(folder, folder, &mut files)?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for PackFile { name, contents, .. } in files {
        if is_block_script(&name) {
            let blocks = |message: String| PackError::Blocks {
                path: name.clone(),
                message,
            };
            let script =
                read_block_script(folder, &name).map_err(|error| blocks(error.to_string()))?;
            let source = translate(&script)
                .map_err(|error| blocks(error.to_string()))?
                .source;
            let lua = block_lua_path(&name).ok_or(PackError::InvalidArchive)?;
            entries.push((lua, source.into_bytes()));
        } else if name == crate::MANIFEST_FILE {
            entries.push((name, manifest_without_build_settings(&contents)));
        } else if covered(&name) {
            entries.push((name, contents));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = Sha256::new();
    hasher.update(b"axcenity-content\0");
    hasher.update(CONTENT_HASH_VERSION.to_le_bytes());
    for pair in entries.windows(2) {
        if pair[0].0 == pair[1].0 {
            // A block script and a Lua file by the same name, as packing.
            return Err(PackError::InvalidArchive);
        }
    }
    for (name, contents) in &entries {
        hasher.update((name.len() as u64).to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update((contents.len() as u64).to_le_bytes());
        hasher.update(contents);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Whether a packed file's content is part of the hash.
fn covered(name: &str) -> bool {
    if name.starts_with(axcenity_avatar::LIBRARY_FOLDER) {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    [".lua", ".luau", ".json", ".css"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// The manifest with keys in order and without `developer_console`, which
/// a build profile sets in the game's copy. One that isn't JSON counts as
/// it is (the game won't load it anyway).
fn manifest_without_build_settings(bytes: &[u8]) -> Vec<u8> {
    let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_slice(bytes) else {
        return bytes.to_vec();
    };
    fields.remove("developer_console");
    let sorted: std::collections::BTreeMap<_, _> = fields.into_iter().collect();
    serde_json::to_vec(&sorted).unwrap_or_else(|_| bytes.to_vec())
}

#[cfg(test)]
mod tests {
    //! Written before the code: a project and the game built from it
    //! match, an edit to a script or data doesn't, and media doesn't count.

    use axcenity_platform::fs;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::{PackOptions, pack_game, pack_game_with, unpack_game};

    fn sample(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../samples/projects")
            .join(name)
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-content-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    #[test]
    fn a_project_and_the_games_built_from_it_have_one_hash() {
        // `touched-blocks` has block scripts, `character` UI and data.
        for name in ["part", "touched-blocks", "character"] {
            let folder = sample(name);
            let hash = content_hash(&folder).unwrap();
            assert_eq!(hash.len(), 64);
            assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(
                content_hash(&folder).unwrap(),
                hash,
                "{name}: the same twice"
            );
            let plain = scratch(&format!("{name}-plain"));
            unpack_game(&pack_game(&folder).unwrap(), &plain).unwrap();
            assert_eq!(content_hash(&plain).unwrap(), hash, "{name}: packed");
            // What Build Game does: cooked-only, its own console setting.
            let built = scratch(&format!("{name}-built"));
            let options = PackOptions {
                cooked_only: true,
                compression_level: 0,
                developer_console: Some(true),
                used_character_parts_only: true,
                max_texture_size: 0,
            };
            unpack_game(&pack_game_with(&folder, options).unwrap(), &built).unwrap();
            assert_eq!(content_hash(&built).unwrap(), hash, "{name}: built");
            let _ = fs::remove_dir_all(plain);
            let _ = fs::remove_dir_all(built);
        }
    }

    #[test]
    fn an_edited_script_or_data_file_changes_the_hash_and_media_does_not() {
        let folder = scratch("edited");
        copy(&sample("part"), &folder);
        let before = content_hash(&folder).unwrap();
        // Media isn't covered.
        fs::create_dir_all(folder.join("assets/textures")).unwrap();
        fs::write(folder.join("assets/textures/new.png"), b"not really a png").unwrap();
        assert_eq!(content_hash(&folder).unwrap(), before);
        // A data table is.
        fs::create_dir_all(folder.join("assets/data")).unwrap();
        fs::write(folder.join("assets/data/speed.data.json"), b"{}").unwrap();
        let with_data = content_hash(&folder).unwrap();
        assert_ne!(with_data, before);
        // So is a script, by a single byte.
        let script = fs::read_dir(folder.join("scripts"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|e| e == "lua"))
            .expect("the part sample has a Lua script");
        let mut text = fs::read(&script).unwrap();
        text.push(b' ');
        fs::write(&script, text).unwrap();
        assert_ne!(content_hash(&folder).unwrap(), with_data);
        // Files a game file leaves out (editing state) don't count.
        let edited = content_hash(&folder).unwrap();
        fs::create_dir_all(folder.join(".axcenity")).unwrap();
        fs::write(folder.join(".axcenity/notes.json"), b"{}").unwrap();
        assert_eq!(content_hash(&folder).unwrap(), edited);
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_file_added_to_a_game_unpacks_with_it_and_leaves_the_hash_alone() {
        let folder = sample("part");
        let mut game = pack_game(&folder).unwrap();
        crate::add_to_game(&mut game, "content-signature.json", b"{\"signed\":true}\n").unwrap();
        // Not twice, and not into something that isn't a game.
        assert!(crate::add_to_game(&mut game, "content-signature.json", b"{}").is_err());
        assert!(crate::add_to_game(&mut b"junk".to_vec(), "a.json", b"{}").is_err());
        let unpacked = scratch("added");
        unpack_game(&game, &unpacked).unwrap();
        assert_eq!(
            fs::read(unpacked.join("content-signature.json")).unwrap(),
            b"{\"signed\":true}\n"
        );
        assert_eq!(
            content_hash(&unpacked).unwrap(),
            content_hash(&folder).unwrap()
        );
        let _ = fs::remove_dir_all(unpacked);
    }

    #[test]
    fn the_manifests_console_setting_is_a_build_setting_and_the_rest_counts() {
        let folder = scratch("manifest");
        copy(&sample("part"), &folder);
        let before = content_hash(&folder).unwrap();
        let path = folder.join(crate::MANIFEST_FILE);
        let mut manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        manifest["developer_console"] = serde_json::Value::Bool(false);
        fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
        assert_eq!(content_hash(&folder).unwrap(), before);
        manifest["version"] = serde_json::Value::String("9.9.9".to_owned());
        fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
        assert_ne!(content_hash(&folder).unwrap(), before);
        let _ = fs::remove_dir_all(folder);
    }
}
