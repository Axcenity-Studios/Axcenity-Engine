//! Stable asset IDs (roadmap L2): each imported file under `assets/` (a
//! model, texture, sky, sound or font) gets an ID that stays with it when
//! it's renamed or moved, kept in a sidecar next to it
//! (`ship.glb` has `ship.glb.import.json`).
//!
//! A reference can name a file by its ID (`ax://…`, `references.rs`), so
//! it keeps working when the file moves; paths still work everywhere. The
//! IDs are also how the editor notices a file that was renamed or moved
//! outside it: `.axcenity/asset-ids.json` remembers each path's
//! ID, and a path that's gone whose ID is now somewhere else was moved
//! there ([`moved_assets`]), which Asset Check offers as the fix.

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::cooked::write_whole;
use crate::{AUDIO_EXTENSIONS, HDR_SKY_EXTENSIONS, MESH_EDIT_FOLDER_SUFFIX, TEXTURE_EXTENSIONS};

/// What a sidecar's name adds to its file's.
pub const IMPORT_SUFFIX: &str = ".import.json";

/// Where the editor remembers which ID each path had, inside the project.
pub const KNOWN_IDS_FILE: &str = ".axcenity/asset-ids.json";

const SCHEME: &str = "ax://";

/// Crockford's base 32, in lower case: no `i`, `l`, `o` or `u`.
const DIGITS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// 128 bits as 26 digits of base 32.
const DIGIT_COUNT: usize = 26;

const FORMAT_VERSION: u32 = 1;

/// An asset's stable ID, written `ax://` and 26 digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(u128);

impl AssetId {
    /// A new ID, different from every other one made.
    pub fn new() -> AssetId {
        // `RandomState` is seeded from the system's randomness; the time
        // and a count keep two made at once apart even so.
        static MADE: AtomicU64 = AtomicU64::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let now = axcenity_platform::system_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let half = |salt: u64| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u128(now);
            hasher.write_u64(made);
            hasher.write_u64(salt);
            hasher.write_u32(axcenity_platform::process_id());
            hasher.finish()
        };
        AssetId(u128::from(half(1)) << 64 | u128::from(half(2)))
    }
}

impl Default for AssetId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut digits = [0u8; DIGIT_COUNT];
        for (place, digit) in digits.iter_mut().rev().enumerate() {
            *digit = DIGITS[((self.0 >> (place * 5)) & 31) as usize];
        }
        write!(
            f,
            "{SCHEME}{}",
            std::str::from_utf8(&digits).expect("ASCII")
        )
    }
}

impl FromStr for AssetId {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || format!("`{text}` isn't an asset ID (ax:// and 26 letters and digits)");
        let digits = text.strip_prefix(SCHEME).ok_or_else(bad)?;
        if digits.len() != DIGIT_COUNT {
            return Err(bad());
        }
        let mut value: u128 = 0;
        for (index, byte) in digits.bytes().enumerate() {
            let digit = DIGITS
                .iter()
                .position(|&known| known == byte.to_ascii_lowercase())
                .ok_or_else(bad)?;
            // The first digit holds only the top 3 bits (26 × 5 = 130).
            if index == 0 && digit > 7 {
                return Err(bad());
            }
            value = value << 5 | digit as u128;
        }
        Ok(AssetId(value))
    }
}

impl Serialize for AssetId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for AssetId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// A sidecar's contents.
#[derive(Serialize, Deserialize)]
struct ImportFile {
    format_version: u32,
    uid: AssetId,
    /// The import preset picked for this file (R12), if one was; else
    /// its folder's, or Default (`import_presets.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preset: Option<String>,
    /// The file this one was converted from on import (a USD file made
    /// into a `.glb`, ADR-0027), by its name, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    converted_from: Option<String>,
}

/// The project path of the sidecar of the file at `relative`.
pub fn import_path(relative: &str) -> String {
    format!("{relative}{IMPORT_SUFFIX}")
}

/// Whether `path` is a sidecar.
pub fn is_import_file(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(IMPORT_SUFFIX)
}

/// Whether the file at `path` is one that gets an ID: a model, texture,
/// sky, sound or font file. The project's own JSON files (materials,
/// prefabs, clips, tables) don't.
pub fn takes_asset_id(path: &str) -> bool {
    let Some((_, extension)) = path.rsplit_once('.') else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();
    let extension = extension.as_str();
    crate::MODEL_EXTENSIONS.contains(&extension)
        || ["ttf", "otf"].contains(&extension)
        || TEXTURE_EXTENSIONS.contains(&extension)
        || HDR_SKY_EXTENSIONS.contains(&extension)
        || AUDIO_EXTENSIONS.contains(&extension)
}

/// A sidecar's bytes for `id`.
pub fn encode_import_file(id: AssetId) -> Vec<u8> {
    encode_import_file_with(id, None)
}

/// A sidecar's bytes for `id`, with the import preset picked for its file
/// (R12), if any.
pub fn encode_import_file_with(id: AssetId, preset: Option<&str>) -> Vec<u8> {
    encode(&ImportFile {
        format_version: FORMAT_VERSION,
        uid: id,
        preset: preset.map(str::to_owned),
        converted_from: None,
    })
}

fn encode(file: &ImportFile) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(file).expect("plain data");
    text.push('\n');
    text.into_bytes()
}

/// A sidecar's bytes with a new ID in place of its own, keeping the rest
/// of it, and the old and new IDs: for a copy of a file brought in beside
/// the project's own (a package's Keep both), which mustn't share its ID.
/// `None` when `bytes` isn't a sidecar.
pub fn renew_import_file(bytes: &[u8]) -> Option<(AssetId, AssetId, Vec<u8>)> {
    let mut file: ImportFile = serde_json::from_slice(bytes).ok()?;
    let old = file.uid;
    file.uid = AssetId::new();
    Some((old, file.uid, encode(&file)))
}

fn read_import_file(project: &Path, relative: &str) -> Option<ImportFile> {
    #[cfg(test)]
    SIDECAR_READS.with(|reads| reads.set(reads.get() + 1));
    let bytes = fs::read(project.join(import_path(relative))).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The sidecar bytes that give the project file `relative` the preset
/// `preset` (`None`: no pick of its own), keeping its asset ID (a new one if
/// it has none yet) and the rest of its sidecar.
pub(crate) fn encode_with_preset(project: &Path, relative: &str, preset: Option<&str>) -> Vec<u8> {
    let mut file = read_import_file(project, relative).unwrap_or(ImportFile {
        format_version: FORMAT_VERSION,
        uid: AssetId::new(),
        preset: None,
        converted_from: None,
    });
    file.format_version = FORMAT_VERSION;
    file.preset = preset.map(str::to_owned);
    encode(&file)
}

/// The name of the file the project file `relative` was converted from on
/// import (ADR-0027), if its sidecar says.
pub fn read_converted_from(project: &Path, relative: &str) -> Option<String> {
    read_import_file(project, relative)?.converted_from
}

/// Notes in the sidecar of the project file `relative` (writing one, with a
/// new ID, if it has none) that it was converted on import from the file
/// named `source`, such as `Kitchen.usdz`.
pub fn note_converted_from(project: &Path, relative: &str, source: &str) -> io::Result<()> {
    let mut file = read_import_file(project, relative).unwrap_or(ImportFile {
        format_version: FORMAT_VERSION,
        uid: AssetId::new(),
        preset: None,
        converted_from: None,
    });
    file.converted_from = Some(source.to_owned());
    write_whole(&project.join(import_path(relative)), &encode(&file))
}

/// The import preset picked for the project file `relative` in its sidecar
/// (R12), if there's a sidecar that can be read and it names one.
pub fn read_preset(project: &Path, relative: &str) -> Option<String> {
    read_import_file(project, relative)?.preset
}

/// The ID of the project file `relative`, if it has a sidecar that can be
/// read.
pub fn read_asset_id(project: &Path, relative: &str) -> Option<AssetId> {
    Some(read_import_file(project, relative)?.uid)
}

/// The ID of the project file `relative`, giving it one first (writing its
/// sidecar) if it's a file under `assets/` that takes one and has none:
/// for the editor, before it writes a reference to a file just imported.
/// `None` for a file that takes no ID or isn't there.
pub fn give_asset_id(project: &Path, relative: &str) -> io::Result<Option<AssetId>> {
    if let Some(id) = read_asset_id(project, relative) {
        return Ok(Some(id));
    }
    if !relative.starts_with("assets/")
        || !takes_asset_id(relative)
        || !project.join(relative).fs_is_file()
    {
        return Ok(None);
    }
    let id = AssetId::new();
    write_whole(
        &project.join(import_path(relative)),
        &encode_import_file(id),
    )?;
    Ok(Some(id))
}

// How many sidecars this thread read, for tests.
#[cfg(test)]
thread_local! {
    pub(crate) static SIDECAR_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the project file `relative` is one [`id_files`] would list, if
/// it's there: under `assets/`, outside hidden and mesh-edit folders, and
/// of a kind that takes an ID.
pub(crate) fn is_id_file(relative: &str) -> bool {
    let Some(inside) = relative.strip_prefix("assets/") else {
        return false;
    };
    let mut folders = inside.split('/').rev().skip(1);
    takes_asset_id(relative)
        && !inside.split('/').any(|name| name.starts_with('.'))
        && !folders.any(|name| name.ends_with(MESH_EDIT_FOLDER_SUFFIX))
}

/// Every file under the project's `assets/` that takes an ID, as project
/// paths with `/` between folders, in order.
pub fn id_files(project: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![("assets".to_owned(), project.join("assets"))];
    while let Some((relative, folder)) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{relative}/{name}");
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !name.ends_with(MESH_EDIT_FOLDER_SUFFIX) {
                    folders.push((path, entry.path()));
                }
            } else if takes_asset_id(&path) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Each file under `assets/` that has an ID, with it.
pub fn asset_ids(project: &Path) -> BTreeMap<String, AssetId> {
    id_files(project)
        .into_iter()
        .filter_map(|path| Some((read_asset_id(project, &path)?, path)))
        .map(|(id, path)| (path, id))
        .collect()
}

/// Gives every file under `assets/` that takes an ID one, writing its
/// sidecar, and remembers each path's ID in [`KNOWN_IDS_FILE`]. A file
/// that has another's ID (a copy made outside the editor, sidecar and all)
/// gets a new one; the file that had it last time keeps it. A file with no
/// sidecar that has the same bytes as one that's gone, whose sidecar was
/// left behind (moved outside the editor without it, EA04-13), takes that
/// sidecar and its ID instead of a new one. Returns how many sidecars were
/// written.
pub fn give_asset_ids(project: &Path) -> io::Result<usize> {
    let known = read_known(project);
    let mut ids: BTreeMap<String, Option<AssetId>> = id_files(project)
        .into_iter()
        .map(|path| {
            let id = read_asset_id(project, &path);
            (path, id)
        })
        .collect();
    let bare: BTreeSet<String> = ids
        .iter()
        .filter(|(_, id)| id.is_none())
        .map(|(path, _)| path.clone())
        .collect();

    // One file keeps each ID: the one that had it before, else the first.
    let mut holders: BTreeMap<AssetId, Vec<String>> = BTreeMap::new();
    for (path, id) in &ids {
        if let Some(id) = id {
            holders.entry(*id).or_default().push(path.clone());
        }
    }
    for (id, paths) in holders {
        let keeper = paths
            .iter()
            .find(|path| known.get(*path).map(Known::id) == Some(id))
            .unwrap_or(&paths[0])
            .clone();
        for path in paths {
            if path != keeper {
                ids.insert(path, None);
            }
        }
    }

    let stamps: BTreeMap<String, Stamp> = ids
        .keys()
        .filter_map(|path| Some((path.clone(), stamp_of(project, path, known.get(path))?)))
        .collect();
    let live: BTreeSet<AssetId> = ids.values().flatten().copied().collect();
    let mut adopt = adoptions(project, &known, &live, &bare, &stamps);

    let mut written = 0;
    let mut current = BTreeMap::new();
    for (path, id) in ids {
        let id = match id {
            Some(id) => id,
            None => match adopt.remove(&path) {
                // Its sidecar comes along: its ID, preset and the rest.
                Some((old, id)) => {
                    let left = project.join(import_path(&old));
                    write_whole(&project.join(import_path(&path)), &fs::read(&left)?)?;
                    let _ = fs::remove_file(left);
                    written += 1;
                    id
                }
                None => {
                    // A copy keeps the preset its original's sidecar picked.
                    let id = AssetId::new();
                    let preset = read_preset(project, &path);
                    write_whole(
                        &project.join(import_path(&path)),
                        &encode_import_file_with(id, preset.as_deref()),
                    )?;
                    written += 1;
                    id
                }
            },
        };
        let entry = match stamps.get(&path) {
            Some(stamp) => Known::Stamped {
                id,
                len: stamp.len,
                modified: stamp.modified,
                hash: stamp.hash,
            },
            None => Known::Id(id),
        };
        current.insert(path, entry);
    }
    remember(project, &known, current)?;
    Ok(written)
}

/// A file's length, modified time and content hash, as [`KNOWN_IDS_FILE`]
/// keeps them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: u64,
    hash: u64,
}

/// `path`'s stamp: the one known when its length and time are the same,
/// else read and hashed now (once for each file, then again only when it
/// changes).
fn stamp_of(project: &Path, path: &str, known: Option<&Known>) -> Option<Stamp> {
    let meta = fs::metadata(project.join(path)).ok()?;
    let (len, modified) = (meta.len(), crate::cooked::modified_nanos(&meta));
    if let Some(stamp) = known.and_then(Known::stamp)
        && (stamp.len, stamp.modified) == (len, modified)
    {
        return Some(stamp);
    }
    let bytes = fs::read(project.join(path)).ok()?;
    Some(Stamp {
        len: bytes.len() as u64,
        modified,
        hash: crate::cooked::content_hash(&bytes),
    })
}

/// The files without a sidecar (`bare`) that take a left-behind sidecar,
/// each with that sidecar's file and ID: a file that's gone, whose sidecar
/// is still there and whose ID nothing has, with the same bytes as the new
/// file. Only one to one: with two left-behind sidecars or two new files
/// of the same bytes, nobody can tell which went where.
fn adoptions(
    project: &Path,
    known: &BTreeMap<String, Known>,
    live: &BTreeSet<AssetId>,
    bare: &BTreeSet<String>,
    stamps: &BTreeMap<String, Stamp>,
) -> BTreeMap<String, (String, AssetId)> {
    type Matches = (Vec<(String, AssetId)>, Vec<String>);
    let mut by_bytes: BTreeMap<(u64, u64), Matches> = BTreeMap::new();
    for (path, entry) in known {
        let Some(stamp) = entry.stamp() else {
            continue;
        };
        if project.join(path).fs_exists() || live.contains(&entry.id()) {
            continue;
        }
        // The sidecar left behind, still naming the ID it had.
        if read_asset_id(project, path) == Some(entry.id()) {
            let slot = by_bytes.entry((stamp.len, stamp.hash)).or_default();
            slot.0.push((path.clone(), entry.id()));
        }
    }
    if by_bytes.is_empty() {
        return BTreeMap::new();
    }
    for path in bare {
        if let Some(stamp) = stamps.get(path)
            && let Some(slot) = by_bytes.get_mut(&(stamp.len, stamp.hash))
        {
            slot.1.push(path.clone());
        }
    }
    by_bytes
        .into_values()
        .filter_map(|(mut gone, mut new)| {
            (gone.len() == 1 && new.len() == 1).then(|| (new.remove(0), gone.remove(0)))
        })
        .collect()
}

/// What the editor last saw of a file: its ID and, since EA04-13, its
/// length, modified time and content hash, so a file moved without its
/// sidecar can be matched with the sidecar it left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Known {
    Stamped {
        id: AssetId,
        len: u64,
        modified: u64,
        hash: u64,
    },
    /// As written before: the ID alone.
    Id(AssetId),
}

impl Known {
    fn id(&self) -> AssetId {
        match *self {
            Known::Stamped { id, .. } | Known::Id(id) => id,
        }
    }

    fn stamp(&self) -> Option<Stamp> {
        match *self {
            Known::Stamped {
                len,
                modified,
                hash,
                ..
            } => Some(Stamp {
                len,
                modified,
                hash,
            }),
            Known::Id(_) => None,
        }
    }
}

/// Keeps `current` as the known IDs, with the paths known before that are
/// gone but whose IDs are somewhere now (those were moved, and Asset Check
/// still has to point their references at the new place) or whose sidecar
/// is still there (left behind, for a file moved without it to take later).
fn remember(
    project: &Path,
    known: &BTreeMap<String, Known>,
    mut current: BTreeMap<String, Known>,
) -> io::Result<()> {
    let live: BTreeSet<AssetId> = current.values().map(Known::id).collect();
    for (path, entry) in known {
        if !current.contains_key(path)
            && !project.join(path).fs_exists()
            && (live.contains(&entry.id()) || project.join(import_path(path)).fs_is_file())
        {
            current.insert(path.clone(), *entry);
        }
    }
    if &current == known {
        return Ok(());
    }
    let mut text = serde_json::to_string_pretty(&current).expect("plain data");
    text.push('\n');
    write_whole(&project.join(KNOWN_IDS_FILE), text.as_bytes())
}

/// What the editor last saw, by path.
fn read_known(project: &Path) -> BTreeMap<String, Known> {
    fs::read(project.join(KNOWN_IDS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Files that were renamed or moved outside the editor, sidecar and all:
/// each known path that's gone, with where its ID is now. Reads only.
pub fn moved_assets(project: &Path) -> BTreeMap<String, String> {
    let known = read_known(project);
    let gone: Vec<(&String, AssetId)> = known
        .iter()
        .filter(|(path, _)| !project.join(path).fs_exists())
        .map(|(path, entry)| (path, entry.id()))
        .collect();
    if gone.is_empty() {
        return BTreeMap::new();
    }
    let now: BTreeMap<AssetId, String> = asset_ids(project)
        .into_iter()
        .map(|(path, id)| (id, path))
        .collect();
    gone.into_iter()
        .filter_map(|(path, id)| Some((path.clone(), now.get(&id)?.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-asset-ids-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("assets/models")).unwrap();
        fs::create_dir_all(folder.join("assets/textures")).unwrap();
        folder
    }

    #[test]
    fn an_id_reads_back_from_its_text() {
        let id = AssetId::new();
        let text = id.to_string();
        assert!(text.starts_with("ax://"));
        assert_eq!(text.len(), 5 + DIGIT_COUNT);
        assert_eq!(text.parse::<AssetId>(), Ok(id));
        assert_eq!(
            text.to_uppercase().replace("AX://", "ax://").parse(),
            Ok(id)
        );
        assert_ne!(AssetId::new(), id);
        assert_eq!(
            AssetId(u128::MAX).to_string().parse(),
            Ok(AssetId(u128::MAX))
        );
        for bad in [
            "",
            "ax://",
            "ax://0",
            "rbx://00000000000000000000000000",
            "ax://8zzzzzzzzzzzzzzzzzzzzzzzzz",
            "ax://0000000000000000000000000u",
        ] {
            assert!(bad.parse::<AssetId>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_converted_file_keeps_its_source_through_a_preset_change() {
        let project = project("converted");
        let glb = "assets/models/kitchen.glb";
        fs::write(project.join(glb), b"glb").unwrap();
        assert_eq!(read_converted_from(&project, glb), None);
        note_converted_from(&project, glb, "Kitchen.usdz").unwrap();
        let id = read_asset_id(&project, glb).expect("a sidecar with an ID");
        assert_eq!(
            read_converted_from(&project, glb).as_deref(),
            Some("Kitchen.usdz")
        );
        // Picking a preset keeps the ID and the note.
        let bytes =
            crate::import_presets::sidecar_with_preset(&project, glb, Some("Small")).unwrap();
        fs::write(project.join(import_path(glb)), bytes).unwrap();
        assert_eq!(read_asset_id(&project, glb), Some(id));
        assert_eq!(read_preset(&project, glb).as_deref(), Some("Small"));
        assert_eq!(
            read_converted_from(&project, glb).as_deref(),
            Some("Kitchen.usdz")
        );
        let _ = fs::remove_dir_all(&project);
    }

    #[test]
    fn imported_files_get_ids_once_and_project_files_none() {
        let project = project("give");
        for file in [
            "assets/models/ship.glb",
            "assets/textures/wood.png",
            "assets/data/items.data.json",
            "assets/materials/wood.material.json",
        ] {
            fs::create_dir_all(project.join(file).parent().unwrap()).unwrap();
            fs::write(project.join(file), file).unwrap();
        }
        assert_eq!(give_asset_ids(&project).unwrap(), 2);
        let ids = asset_ids(&project);
        assert_eq!(
            ids.keys().collect::<Vec<_>>(),
            ["assets/models/ship.glb", "assets/textures/wood.png"]
        );
        assert!(project.join("assets/models/ship.glb.import.json").is_file());
        // A second pass keeps them.
        assert_eq!(give_asset_ids(&project).unwrap(), 0);
        assert_eq!(asset_ids(&project), ids);
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_file_moved_outside_the_editor_is_found_by_its_id() {
        let project = project("moved");
        fs::write(project.join("assets/models/ship.glb"), "ship").unwrap();
        give_asset_ids(&project).unwrap();
        let id = read_asset_id(&project, "assets/models/ship.glb").unwrap();

        // Renamed and moved, sidecar and all, in a file manager.
        fs::create_dir_all(project.join("assets/models/boats")).unwrap();
        for (from, to) in [
            ("assets/models/ship.glb", "assets/models/boats/schooner.glb"),
            (
                "assets/models/ship.glb.import.json",
                "assets/models/boats/schooner.glb.import.json",
            ),
        ] {
            fs::rename(project.join(from), project.join(to)).unwrap();
        }
        let moved = BTreeMap::from([(
            "assets/models/ship.glb".to_owned(),
            "assets/models/boats/schooner.glb".to_owned(),
        )]);
        assert_eq!(moved_assets(&project), moved);
        // Another pass remembers the new path and still knows the old one.
        assert_eq!(give_asset_ids(&project).unwrap(), 0);
        assert_eq!(
            read_asset_id(&project, "assets/models/boats/schooner.glb"),
            Some(id)
        );
        assert_eq!(moved_assets(&project), moved);

        // Once it's deleted, nothing was moved.
        fs::remove_file(project.join("assets/models/boats/schooner.glb")).unwrap();
        give_asset_ids(&project).unwrap();
        assert!(moved_assets(&project).is_empty());
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_copy_with_its_sidecar_gets_a_new_id_and_the_original_keeps_its_own() {
        let project = project("copied");
        fs::write(project.join("assets/textures/b.png"), "b").unwrap();
        give_asset_ids(&project).unwrap();
        let id = read_asset_id(&project, "assets/textures/b.png").unwrap();
        // Copied before itself in name order, so "first" would pick the copy.
        for (from, to) in [
            ("assets/textures/b.png", "assets/textures/a.png"),
            (
                "assets/textures/b.png.import.json",
                "assets/textures/a.png.import.json",
            ),
        ] {
            fs::copy(project.join(from), project.join(to)).unwrap();
        }
        assert_eq!(give_asset_ids(&project).unwrap(), 1);
        assert_eq!(read_asset_id(&project, "assets/textures/b.png"), Some(id));
        let copy = read_asset_id(&project, "assets/textures/a.png").unwrap();
        assert_ne!(copy, id);
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_file_moved_without_its_sidecar_takes_the_one_it_left_behind() {
        // EA04-13: a file manager, `git mv` or a re-export moved the model
        // and left `ship.glb.import.json` where it was.
        let project = project("left-behind");
        let ship = "assets/models/ship.glb";
        fs::write(project.join(ship), "ship bytes").unwrap();
        write_whole(
            &project.join(import_path(ship)),
            &encode_import_file_with(AssetId::new(), Some("Hero")),
        )
        .unwrap();
        give_asset_ids(&project).unwrap();
        let id = read_asset_id(&project, ship).unwrap();

        let renamed = "assets/models/ship2.glb";
        // A pass may run between the file going and coming back.
        fs::rename(project.join(ship), project.join("ship.glb")).unwrap();
        assert_eq!(give_asset_ids(&project).unwrap(), 0);
        fs::rename(project.join("ship.glb"), project.join(renamed)).unwrap();
        assert_eq!(give_asset_ids(&project).unwrap(), 1);
        assert_eq!(read_asset_id(&project, renamed), Some(id));
        assert_eq!(read_preset(&project, renamed).as_deref(), Some("Hero"));
        assert!(
            !project.join(import_path(ship)).exists(),
            "the sidecar moved"
        );
        assert_eq!(
            moved_assets(&project),
            BTreeMap::from([(ship.to_owned(), renamed.to_owned())])
        );
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_new_file_with_other_bytes_or_two_alike_gets_a_new_id() {
        let project = project("left-behind-unsure");
        for name in ["a", "b", "c"] {
            let path = format!("assets/textures/{name}.png");
            let bytes = if name == "c" { "other" } else { "same" };
            fs::write(project.join(&path), bytes).unwrap();
        }
        give_asset_ids(&project).unwrap();
        let ids: Vec<AssetId> = ["a", "b", "c"]
            .iter()
            .map(|name| read_asset_id(&project, &format!("assets/textures/{name}.png")).unwrap())
            .collect();
        // Two of the same bytes moved: which is which can't be told.
        for (from, to) in [("a", "x"), ("b", "y"), ("c", "z")] {
            fs::rename(
                project.join(format!("assets/textures/{from}.png")),
                project.join(format!("assets/textures/{to}.png")),
            )
            .unwrap();
        }
        // And `z` was changed on the way.
        fs::write(project.join("assets/textures/z.png"), "changed").unwrap();
        assert_eq!(give_asset_ids(&project).unwrap(), 3);
        for (name, old) in ["x", "y", "z"].iter().zip(&ids) {
            let now = read_asset_id(&project, &format!("assets/textures/{name}.png")).unwrap();
            assert_ne!(now, *old, "{name}");
        }
        // The sidecars left behind stay, for Asset Check to show.
        assert!(project.join("assets/textures/a.png.import.json").is_file());
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn known_ids_written_before_stamps_still_read() {
        let project = project("old-known");
        let id = AssetId::new();
        fs::write(project.join("assets/textures/a.png"), "a").unwrap();
        fs::write(
            project.join(import_path("assets/textures/a.png")),
            encode_import_file(id),
        )
        .unwrap();
        write_whole(
            &project.join(KNOWN_IDS_FILE),
            format!("{{\"assets/textures/a.png\": \"{id}\"}}").as_bytes(),
        )
        .unwrap();
        assert_eq!(
            read_known(&project).get("assets/textures/a.png"),
            Some(&Known::Id(id))
        );
        give_asset_ids(&project).unwrap();
        let known = read_known(&project);
        let entry = known.get("assets/textures/a.png").unwrap();
        assert_eq!(entry.id(), id);
        assert_eq!(entry.stamp().unwrap().len, 1);
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_damaged_sidecar_is_replaced() {
        let project = project("damaged");
        fs::write(project.join("assets/textures/a.png"), "a").unwrap();
        fs::write(project.join("assets/textures/a.png.import.json"), "{").unwrap();
        assert_eq!(read_asset_id(&project, "assets/textures/a.png"), None);
        assert_eq!(give_asset_ids(&project).unwrap(), 1);
        assert!(read_asset_id(&project, "assets/textures/a.png").is_some());
        let _ = fs::remove_dir_all(project);
    }
}

#[cfg(test)]
mod format_pin {
    #[test]
    fn the_release_files_list_this_format() {
        assert_eq!(
            crate::format_pins::released("asset_ids"),
            super::FORMAT_VERSION
        );
    }
}
