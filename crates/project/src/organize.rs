//! Moving each material's loose texture maps into a folder of their own
//! (the Assets panel's "Move into folders…", `organize_texture_packs` in
//! the editor), and putting maps back where an earlier version of it moved
//! them without changing what names them.
//!
//! Like [`plan_rename`], nothing here writes the project: a plan says what
//! will move, and which materials stay where they are and why. A material
//! stays when anything names one of its maps in a way a move can't change:
//! a model's own texture link, a path relative to the file naming it, a
//! property Rename doesn't know. So after a move nothing looks for a map in
//! its old place.

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::path::Path;

use axcenity_assets::{
    ModelFormat, PackMove, TEXTURE_SET_SUFFIX, import_path, plan_pack_folders, read_texture_set,
    safe_path,
};
use axcenity_core::{Value, World};

use crate::asset_fix::{FileWrite, FixPlan};
use crate::asset_refs::{open_level_file, path_matches, plan_rename};
use crate::validate::project_files;

/// Folders whose maps the engine writes itself and its own files name by a
/// path relative to them: Tree Studio's bark and leaves, which each tree's
/// recipe and model name (and which it writes again where they were if
/// they're missing). Moving them would break every tree.
pub const KEEP_MAPS_IN: [&str; 1] = ["assets/trees/"];

/// Whether Organize may move the image at `path` at all.
pub fn may_organize(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    !KEEP_MAPS_IN.iter().any(|folder| lower.starts_with(folder))
}

/// One material whose maps stay where they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPack {
    /// The material's name, as its folder would have been called.
    pub name: String,
    /// Its maps, as project paths.
    pub files: Vec<String>,
    /// Why, as a sentence part: "`Oak.glb` names `bark_color.jpg` itself".
    pub reason: String,
}

/// What Organize will do: the materials whose maps move, each with where
/// every map goes, and the ones that stay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrganizePlan {
    pub packs: Vec<PackMove>,
    pub kept: Vec<KeptPack>,
}

impl OrganizePlan {
    /// How many files move.
    pub fn file_count(&self) -> usize {
        self.packs.iter().map(|pack| pack.moves.len()).sum()
    }
}

/// What organizing the loose maps among `images` (project paths) would do,
/// with `world` the open level (`open`; `None` for the start level). Each
/// map's move is planned as [`plan_rename`] plans it, and a material moves
/// only if every one of its maps can, with nothing left naming its old
/// place. Writes nothing.
pub fn plan_organize(
    folder: &Path,
    world: &World,
    open: Option<&str>,
    images: &[String],
) -> OrganizePlan {
    let images: Vec<String> = images
        .iter()
        .filter(|path| may_organize(path))
        .cloned()
        .collect();
    let namers = Namers::read(folder);
    let mut plan = OrganizePlan::default();
    for pack in plan_pack_folders(folder, &images) {
        match check_moves(folder, world, open, &namers, &pack.moves) {
            Ok(()) => plan.packs.push(pack),
            Err(reason) => plan.kept.push(KeptPack {
                name: pack.name,
                files: pack.moves.into_iter().map(|(from, _)| from).collect(),
                reason,
            }),
        }
    }
    plan
}

/// Whether every move of `moves` can be made with everything that names
/// the file pointed at its new place.
fn check_moves(
    folder: &Path,
    world: &World,
    open: Option<&str>,
    namers: &Namers,
    moves: &[(String, String)],
) -> Result<(), String> {
    for (from, to) in moves {
        let name = file_name(from);
        let plan = plan_rename(folder, world, open, from, to)
            .map_err(|err| format!("`{name}` can't move: {err}"))?;
        if let Some(other) = namers.left_naming(folder, world, open, from, &plan) {
            return Err(format!(
                "{other} names `{name}` in a way that can't be changed to match"
            ));
        }
    }
    Ok(())
}

/// The maps an earlier Organize moved into a folder of their own while
/// something still names them in their old place: one texture set's maps,
/// each to go back beside the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutBack {
    /// The texture set file Organize made for them.
    pub set: String,
    /// Each map's move, from the folder back to where it was.
    pub moves: Vec<(String, String)>,
}

/// The texture sets Organize made (`<parent>/<Name>/<Name>.texture.json`,
/// assembled from files in the project) whose maps something still names
/// in their old place, `<parent>/<file>`, which isn't there any more. A set
/// whose old places are taken is left out. Writes nothing.
pub fn plan_put_back(folder: &Path, world: &World) -> Vec<PutBack> {
    let sets: Vec<String> = project_files(folder)
        .into_iter()
        .filter(|file| file.starts_with("assets/") && is_organized_set(file))
        .collect();
    if sets.is_empty() {
        return Vec::new();
    }
    let namers = Namers::read(folder);
    let mut found = Vec::new();
    for set_file in sets {
        let Ok(set) = read_texture_set(&folder.join(&set_file)) else {
            continue;
        };
        if !set.source.is_empty() || !set.link.is_empty() {
            continue;
        }
        let pack_folder = parent(&set_file);
        let back_to = parent(pack_folder);
        let mut moves: Vec<(String, String)> = Vec::new();
        for map in &set.maps {
            if parent(&map.path) != pack_folder || moves.iter().any(|(from, _)| *from == map.path) {
                continue;
            }
            moves.push((
                map.path.clone(),
                format!("{back_to}/{}", file_name(&map.path)),
            ));
        }
        let ready = moves
            .iter()
            .all(|(from, to)| folder.join(from).fs_is_file() && !folder.join(to).fs_exists());
        // Organize never makes a set where Tree Studio looks for its maps,
        // so one there came from the older Organize: it goes back even if
        // nothing names it yet, or the next tree grown writes a copy.
        let wanted = moves
            .iter()
            .any(|(_, old)| !may_organize(old) || namers.names(folder, world, old));
        if ready && wanted && !moves.is_empty() {
            found.push(PutBack {
                set: set_file,
                moves,
            });
        }
    }
    found
}

/// Whether `file` is a texture set named after its own folder, as
/// Organize writes them.
fn is_organized_set(file: &str) -> bool {
    let Some(stem) = file
        .rsplit('/')
        .next()
        .and_then(|name| name.strip_suffix(TEXTURE_SET_SUFFIX))
    else {
        return false;
    };
    file_name(parent(file)) == stem
}

/// Puts back every set of [`plan_put_back`] on disk, for a project that
/// isn't open in the editor (`axcenity-editor --put-back-texture-maps`):
/// the maps and their sidecars move back, anything that names their new
/// places is pointed at the old ones again, and a set nothing uses is
/// removed. Each file is written as it's planned, new copies before old
/// files are removed. Returns what was put back.
pub fn put_back_on_disk(folder: &Path) -> Result<Vec<PutBack>, String> {
    // No level is open: its saved file is changed as any other file.
    let world = World::new();
    let found = plan_put_back(folder, &world);
    for put_back in &found {
        for (from, to) in &put_back.moves {
            // Planned after the move before it is written.
            let plan = plan_rename(folder, &world, None, from, to)?;
            write_files(folder, &plan.files)?;
        }
        if crate::find_references(folder, &world, None, &put_back.set).is_empty() {
            write_files(
                folder,
                &[FileWrite {
                    path: put_back.set.clone(),
                    before: None,
                    after: None,
                }],
            )?;
        }
    }
    Ok(found)
}

/// Writes `files` in order: each `after`, or removed for `None`, with an
/// emptied folder removed too.
fn write_files(folder: &Path, files: &[FileWrite]) -> Result<(), String> {
    for write in files {
        let relative = safe_path(&write.path)
            .ok_or_else(|| format!("`{}` isn't a project path", write.path))?;
        let disk = folder.join(relative);
        match &write.after {
            Some(bytes) => {
                if let Some(parent) = disk.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|err| format!("could not write `{}`: {err}", write.path))?;
                }
                fs::write(&disk, bytes)
                    .map_err(|err| format!("could not write `{}`: {err}", write.path))?;
            }
            None => {
                if disk.fs_is_file() {
                    fs::remove_file(&disk)
                        .map_err(|err| format!("could not remove `{}`: {err}", write.path))?;
                }
                if let Some(parent) = disk.parent()
                    && parent != folder
                {
                    // Only if it's empty now.
                    let _ = fs::remove_dir(parent);
                }
            }
        }
    }
    Ok(())
}

/// The project's files that can name an asset by a path: its text files,
/// and the JSON part of its glTF models. Read once for a whole plan.
struct Namers {
    /// Each file's project path and text (lowercase, `\` as `/`).
    texts: Vec<(String, String)>,
    /// Models whose own format can name a texture (FBX, OBJ), read only
    /// when one could name a map beside it.
    models: Vec<String>,
}

/// Files bigger than this aren't read for names: no file that names
/// assets is anywhere near it.
const MAX_TEXT: u64 = 64 * 1024 * 1024;

/// Endings of the files read for names.
const TEXT_ENDINGS: [&str; 13] = [
    "json", "lua", "luau", "axtree", "gltf", "mtl", "toml", "ron", "yaml", "yml", "csv", "xml",
    "usda",
];

impl Namers {
    fn read(folder: &Path) -> Self {
        let mut texts = Vec::new();
        let mut models = Vec::new();
        for file in project_files(folder) {
            let ending = extension(&file);
            let disk = folder.join(&file);
            let text = if TEXT_ENDINGS.contains(&ending.as_str()) {
                if fs::metadata(&disk).map(|meta| meta.len()).unwrap_or(0) > MAX_TEXT {
                    continue;
                }
                fs::read(&disk).ok()
            } else if ending == "glb" {
                glb_json(&disk)
            } else {
                if ModelFormat::of(Path::new(&file)).is_some() {
                    models.push(file);
                }
                continue;
            };
            if let Some(bytes) = text {
                texts.push((file, normalized(&String::from_utf8_lossy(&bytes))));
            }
        }
        Self { texts, models }
    }

    /// Whether anything names the file `path`: an Instance of `world`, a
    /// project file, or a model beside it.
    fn names(&self, folder: &Path, world: &World, path: &str) -> bool {
        world_naming(world, path, &FixPlan::default()).is_some()
            || self
                .texts
                .iter()
                .any(|(file, text)| file != path && names_path(file, text, path))
            || self.model_naming(folder, path).is_some()
    }

    /// Something that would still name `from` after `plan` (its move): the
    /// open world, a project file as `plan` leaves it, or a model whose own
    /// texture link it is. The file itself and its sidecar don't count.
    fn left_naming(
        &self,
        folder: &Path,
        world: &World,
        open: Option<&str>,
        from: &str,
        plan: &FixPlan,
    ) -> Option<String> {
        if let Some(found) = world_naming(world, from, plan) {
            return Some(found);
        }
        let sidecar = import_path(from);
        let level = open_level_file(open);
        for (file, text) in &self.texts {
            if *file == from || *file == sidecar {
                continue;
            }
            let after = match plan.files.iter().find(|write| write.path == *file) {
                Some(write) => match &write.after {
                    Some(bytes) => normalized(&String::from_utf8_lossy(bytes)),
                    None => continue,
                },
                None => text.clone(),
            };
            if names_path(file, &after, from) {
                return Some(if *file == level {
                    format!("the saved level `{file}`")
                } else {
                    format!("`{file}`")
                });
            }
        }
        self.model_naming(folder, from)
            .map(|model| format!("`{model}`"))
    }

    /// An FBX or OBJ model beside `path` (or one folder up, for a
    /// `textures` folder) that has its file name in it.
    fn model_naming(&self, folder: &Path, path: &str) -> Option<String> {
        let here = parent(path).to_ascii_lowercase();
        let up = parent(&here).to_owned();
        let name = file_name(path).to_ascii_lowercase();
        self.models
            .iter()
            .filter(|model| {
                let at = parent(model).to_ascii_lowercase();
                at == here || at == up
            })
            .find(|model| {
                fs::read(folder.join(model.as_str())).is_ok_and(|bytes| {
                    bytes
                        .to_ascii_lowercase()
                        .windows(name.len())
                        .any(|w| w == name.as_bytes())
                })
            })
            .cloned()
    }
}

/// An Instance of `world` with a string naming `path` that `plan` doesn't
/// change, as "`Workspace.Sign`'s Text".
fn world_naming(world: &World, path: &str, plan: &FixPlan) -> Option<String> {
    let path = path.to_ascii_lowercase();
    for id in world.descendants(world.root()) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let strings = instance
            .properties()
            .map(|(name, value)| (name.to_owned(), value, true))
            .chain(
                instance
                    .attributes()
                    .iter()
                    .map(|(name, value)| (name.clone(), value, false)),
            );
        for (name, value, is_property) in strings {
            let Value::String(text) = value else {
                continue;
            };
            if !names_path("", &normalized(text), &path) {
                continue;
            }
            let changed = is_property
                && plan
                    .properties
                    .iter()
                    .any(|fix| fix.id == id && fix.property == name);
            if !changed {
                let owner = world.full_name(id).unwrap_or_else(|| "?".to_owned());
                return Some(format!("`{owner}`'s {name}"));
            }
        }
    }
    None
}

/// Whether `text` (from the project file `file`, [`normalized`]) names
/// `target`: by its project path, by a path relative to `file`'s folder
/// (`textures/x.jpg`, `../x.jpg`), or for a model by its bare name when
/// it's beside the model or in a `textures` folder beside it, where models
/// look for their textures.
fn names_path(file: &str, text: &str, target: &str) -> bool {
    let target = target.to_ascii_lowercase();
    if path_matches(text, &target).next().is_some() {
        return true;
    }
    let base = parent(file).to_ascii_lowercase();
    let mut dir = base.clone();
    let mut up = String::new();
    loop {
        let relative = if dir.is_empty() {
            Some(target.as_str())
        } else {
            target.strip_prefix(&format!("{dir}/"))
        };
        if let Some(relative) = relative {
            let written = format!("{up}{relative}");
            if path_matches(text, &written).next().is_some()
                || path_matches(text, &format!("./{written}")).next().is_some()
            {
                return true;
            }
        }
        if dir.is_empty() {
            break;
        }
        dir = parent(&dir).to_owned();
        up.push_str("../");
    }
    if ModelFormat::of(Path::new(file)).is_some() {
        let name = file_name(&target);
        let beside = if base.is_empty() {
            name.to_owned()
        } else {
            format!("{base}/{name}")
        };
        let in_textures = if base.is_empty() {
            format!("textures/{name}")
        } else {
            format!("{base}/textures/{name}")
        };
        if (target == beside || target == in_textures) && path_matches(text, name).next().is_some()
        {
            return true;
        }
    }
    false
}

/// `text` lowercase (ASCII), with `\` (and JSON's `\\`) as `/`.
fn normalized(text: &str) -> String {
    text.to_ascii_lowercase()
        .replace("\\\\", "/")
        .replace('\\', "/")
}

/// The JSON chunk of the `.glb` at `disk`, read without the rest.
fn glb_json(disk: &Path) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(disk).ok()?;
    let mut header = [0u8; 20];
    file.read_exact(&mut header).ok()?;
    if &header[..4] != b"glTF" || &header[16..20] != b"JSON" {
        return None;
    }
    let length = u32::from_le_bytes(header[12..16].try_into().ok()?) as u64;
    if length > MAX_TEXT {
        return None;
    }
    let mut json = vec![0u8; length as usize];
    file.read_exact(&mut json).ok()?;
    Some(json)
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn extension(path: &str) -> String {
    let name = file_name(path);
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
