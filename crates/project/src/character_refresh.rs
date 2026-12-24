//! Bringing a project's copy of the engine's character packages up to
//! date when the editor opens it ([`refresh_character_packages`]).
//!
//! A project draws its characters from its own `assets/characters/`, a
//! copy of the shipped packages made when its character was first added
//! (`character_library.rs`). An engine update changes the shipped files (a
//! hairstyle's strands, a garment's fit, the base's faces), and before
//! 2026-12-24 nothing but Character Studio's save into a project renewed
//! that copy: Paul's Overgrown Street, copied on 2026-11-26, never drew a
//! strand. Opening a project now renews it, carefully, since it writes
//! into a person's project:
//!
//! - A file is replaced only when it is missing or still exactly a version
//!   the engine shipped at that path (`shipped-versions.txt` beside the
//!   shipped library lists every one, by git blob ID; written by
//!   `assets/characters/shipped_versions.py`). One a person edited is kept
//!   and named; a package whose manifest was edited is kept whole.
//! - A missing file whose name is somewhere else in the project's
//!   `assets/` was moved there (by hand or Organize), so it isn't copied
//!   back as a second copy; it's named instead.
//! - Each file is written beside its place first and then renamed over it,
//!   the manifest last, so a stop halfway leaves every file whole, and the
//!   next open finishes the package. Every file it replaces is copied first
//!   to `.axcenity/character-updates/<time>/` ([`CharacterRefresh::backup`]),
//!   at its path in the library, so it can be put back.
//! - Only packages the project holds are renewed, and the items that
//!   replace one the engine no longer ships (an outfit split into pieces:
//!   the items' `replaces`, `Library::replace_items`) are brought in.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use axcenity_avatar::{Catalogue, Library};
use axcenity_platform::fs::PathExt as _;
use sha1::{Digest as _, Sha1};

use super::*;

/// The file beside the shipped library listing every version of its files
/// the engine has shipped: a line per version, its git blob ID, a space and
/// its path in the library.
pub const SHIPPED_VERSIONS_FILE: &str = "shipped-versions.txt";

/// What [`refresh_character_packages`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CharacterRefresh {
    /// The IDs of the base models and items brought up to date or added
    /// (an outfit's pieces).
    pub updated: Vec<String>,
    /// Library paths of shipped files a person changed, kept as they are.
    pub kept: Vec<String>,
    /// Library paths of shipped files that are missing at their place while
    /// a file of that name is elsewhere in the project: not copied again.
    pub moved: Vec<String>,
    /// The folder holding a copy of every file it replaced, at its path in
    /// the library (inside the project's `.axcenity/character-updates/`);
    /// `None` when it replaced none.
    pub backup: Option<PathBuf>,
}

/// Where [`refresh_character_packages`] keeps the files it replaced, one
/// folder per refresh named by its UTC time.
pub const CHARACTER_UPDATES_FOLDER: &str = ".axcenity/character-updates";

impl CharacterRefresh {
    /// Whether it changed or found nothing worth saying.
    pub fn is_empty(&self) -> bool {
        self.updated.is_empty() && self.kept.is_empty() && self.moved.is_empty()
    }
}

/// Brings the shipped packages in `project`'s character library up to date
/// from the engine's library ([`shipped_character_library`]), as the
/// module says. Nothing when the project has no library or the engine's
/// isn't found.
pub fn refresh_character_packages(project: &Path) -> Result<CharacterRefresh, SaveError> {
    if !project
        .join(CHARACTER_LIBRARY_PATH)
        .join("catalogue.json")
        .fs_is_file()
    {
        return Ok(CharacterRefresh::default());
    }
    let Some(from) = shipped_character_library() else {
        return Ok(CharacterRefresh::default());
    };
    refresh_character_packages_from(project, &from)
}

/// How a project's copy of a shipped file stands.
#[derive(Debug, PartialEq, Eq)]
enum Copy {
    /// Not there.
    Missing,
    /// The shipped file's bytes.
    Current,
    /// A version the engine shipped before.
    Older,
    /// Neither: a person's change.
    Edited,
}

/// [`refresh_character_packages`] from the library in `from`.
pub fn refresh_character_packages_from(
    project: &Path,
    from: &Path,
) -> Result<CharacterRefresh, SaveError> {
    let root = project.join(CHARACTER_LIBRARY_PATH);
    let (mut library, _, _) = Library::read(&root);
    let (shipped, _, _) = Library::read(from);
    let versions = shipped_versions(from);
    let mut names: Option<HashSet<OsString>> = None;
    let mut done = CharacterRefresh::default();
    let stamp = crate::build_profiles::utc_now().replace(':', "-");
    let backup = project.join(CHARACTER_UPDATES_FOLDER).join(stamp);

    // What the project holds, and what replaces what the engine dropped.
    let gone: Vec<&str> = library
        .items
        .keys()
        .filter(|id| !shipped.items.contains_key(*id))
        .map(String::as_str)
        .collect();
    let wanted = |id: &str| {
        library.base(id).is_some()
            || library.item(id).is_some()
            || shipped
                .item(id)
                .is_some_and(|item| item.replaces.iter().any(|old| gone.contains(&&**old)))
    };
    let mut packages: Vec<(String, String, Vec<String>)> = Vec::new();
    for (id, base) in &shipped.bases {
        let Some(manifest) = shipped.manifest_path(id).filter(|_| wanted(id)) else {
            continue;
        };
        let mut files = vec![base.model.file.clone()];
        files.extend(base.model.regions_map.clone());
        files.extend(base.material_maps.iter().map(|map| map.colour_map.clone()));
        let files = files
            .iter()
            .filter_map(|file| shipped.path_of(id, file))
            .collect();
        packages.push((id.clone(), manifest.to_owned(), files));
    }
    for (id, item) in &shipped.items {
        let Some(manifest) = shipped.manifest_path(id).filter(|_| wanted(id)) else {
            continue;
        };
        let files = crate::character_trim::item_files(item)
            .into_iter()
            .filter_map(|file| shipped.path_of(id, file))
            .collect();
        packages.push((id.clone(), manifest.to_owned(), files));
    }

    let stand = |path: &str| -> Copy {
        let (source, target) = (from.join(path), root.join(path));
        if !target.fs_is_file() {
            Copy::Missing
        } else if crate::character_library::same_contents(&source, &target) {
            Copy::Current
        } else if blob_id(&target).is_some_and(|blob| {
            versions
                .get(path)
                .is_some_and(|shipped| shipped.contains(&blob))
        }) {
            Copy::Older
        } else {
            Copy::Edited
        }
    };
    for (id, manifest, mut files) in packages {
        // A shipped ID the project has at a path of its own is the
        // project's.
        if library
            .manifest_path(&id)
            .is_some_and(|listed| listed != manifest)
        {
            continue;
        }
        let manifest_stands = stand(&manifest);
        if manifest_stands == Copy::Edited {
            done.kept.push(manifest);
            continue;
        }
        files.sort_unstable();
        files.dedup();
        let mut writes = Vec::new();
        for file in files
            .into_iter()
            .filter(|file| from.join(file).fs_is_file())
        {
            match stand(&file) {
                Copy::Current => {}
                Copy::Older => writes.push(file),
                Copy::Edited => done.kept.push(file),
                Copy::Missing => {
                    let name = Path::new(&file).file_name().map(OsString::from);
                    let names = names.get_or_insert_with(|| file_names(&project.join("assets")));
                    if name.is_some_and(|name| names.contains(&name)) {
                        done.moved.push(file);
                    } else {
                        writes.push(file);
                    }
                }
            }
        }
        if manifest_stands != Copy::Current {
            writes.push(manifest.clone());
        }
        let entry_differs = match shipped.base(&id) {
            Some(base) => library.base(&id) != Some(base),
            None => library.item(&id) != shipped.item(&id),
        };
        if writes.is_empty() && !entry_differs {
            continue;
        }
        if write_all(from, &root, &writes, &backup)? {
            done.backup = Some(backup.clone());
        }
        match (shipped.base(&id), shipped.item(&id)) {
            (Some(base), _) => library.add_base(&manifest, base.clone()),
            (None, Some(item)) => library.add_item(&manifest, item.clone()),
            (None, None) => {}
        }
        done.updated.push(id);
    }
    if !done.updated.is_empty() {
        let catalogue = root.join("catalogue.json");
        if catalogue.fs_is_file() {
            fs::create_dir_all(&backup).map_err(SaveError::new(&backup))?;
            let kept = backup.join("catalogue.json");
            fs::copy(&catalogue, &kept).map_err(SaveError::new(&kept))?;
            done.backup = Some(backup.clone());
        }
        write_whole(&catalogue, Catalogue::of(&library).to_json().as_bytes())?;
    }
    Ok(done)
}

/// Copies each of `paths` from the library `from` into `root`: all of them
/// beside their places first, then the files they replace copied into
/// `backup`, then each renamed over its place in order (the manifest is
/// last), so no file is ever left half written. Says whether it replaced
/// any (and so wrote `backup`).
fn write_all(from: &Path, root: &Path, paths: &[String], backup: &Path) -> Result<bool, SaveError> {
    let mut staged = Vec::new();
    for path in paths {
        let target = root.join(path);
        let part = part_of(&target);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(SaveError::new(folder))?;
        }
        fs::copy(from.join(path), &part).map_err(SaveError::new(&part))?;
        staged.push((part, target));
    }
    let mut replaced = false;
    for (path, (_, target)) in paths.iter().zip(&staged) {
        if target.fs_is_file() {
            let kept = backup.join(path);
            if let Some(folder) = kept.parent() {
                fs::create_dir_all(folder).map_err(SaveError::new(folder))?;
            }
            fs::copy(target, &kept).map_err(SaveError::new(&kept))?;
            replaced = true;
        }
    }
    for (part, target) in staged {
        fs::rename(&part, &target).map_err(SaveError::new(&target))?;
    }
    Ok(replaced)
}

/// Writes `bytes` to `file` beside it first, then renames it into place.
fn write_whole(file: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let part = part_of(file);
    fs::write(&part, bytes).map_err(SaveError::new(&part))?;
    fs::rename(&part, file).map_err(SaveError::new(file))
}

/// Where a file is written before it's renamed into place.
fn part_of(file: &Path) -> PathBuf {
    let mut name = file.file_name().map(OsString::from).unwrap_or_default();
    name.push(".refresh-part");
    file.with_file_name(name)
}

/// The versions in `from`'s [`SHIPPED_VERSIONS_FILE`], by path. None when
/// it isn't there, so every changed file counts as a person's.
fn shipped_versions(from: &Path) -> HashMap<String, HashSet<String>> {
    let mut versions: HashMap<String, HashSet<String>> = HashMap::new();
    let text = fs::read_to_string(from.join(SHIPPED_VERSIONS_FILE)).unwrap_or_default();
    for line in text.lines() {
        if let Some((blob, path)) = line.split_once(' ') {
            versions
                .entry(path.to_owned())
                .or_default()
                .insert(blob.to_owned());
        }
    }
    versions
}

/// `file`'s git blob ID (the SHA-1 of `blob <length>\0` and its bytes), as
/// `git hash-object` gives it.
fn blob_id(file: &Path) -> Option<String> {
    let bytes = fs::read(file).ok()?;
    let mut hash = Sha1::new();
    hash.update(format!("blob {}\0", bytes.len()).as_bytes());
    hash.update(&bytes);
    Some(
        hash.finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

/// The names of every file under `folder`.
fn file_names(folder: &Path) -> HashSet<OsString> {
    let mut names = HashSet::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                Ok(_) => {
                    names.insert(entry.file_name());
                }
                Err(_) => {}
            }
        }
    }
    names
}

#[cfg(test)]
#[path = "character_refresh_tests.rs"]
mod tests;
