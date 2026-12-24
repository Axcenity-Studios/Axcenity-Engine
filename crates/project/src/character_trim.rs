//! What a built game leaves out of its character library (production
//! readiness P2.3): the skins and items no character in the game uses.
//!
//! A project's library (`assets/characters/`, [`crate::character_library`])
//! holds every skin its base model can draw (22 photographed skins, 78 MB
//! once cooked: half a small game) and the items its characters name or
//! might put on (the underwear that follows the body type). A game that
//! never changes a look while it runs needs only what its looks resolve
//! to. So the game file gets, for every look in the world, the levels, the
//! prefabs, `*.character.json` files and the library's presets, the skins
//! each resolves to (the nearest and the one its Age fades toward) and the
//! items it wears; the rest is left out, and the game's copies of
//! `catalogue.json` and the base manifest list only what ships, so a look
//! changed at run time gets the nearest skin that shipped and the problem
//! "an item the library lacks" for a left-out item, never a missing file.
//!
//! What's kept whatever the looks say: every skin, when a script calls
//! `SetParameter` (a look whose age or body type changes may need any
//! one), and every item a script names by ID. A build profile turns all
//! of it off (`used_character_parts_only`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use axcenity_avatar::{Description, ItemManifest, LIBRARY_FOLDER, Library};

use crate::packed::PackFile;

/// The classes whose `Data` is a look, by the names a world file uses.
const LOOK_CLASSES: [&str; 2] = ["AvatarLook", "HumanoidDescription"];

/// A script that changes a look's parameters may need any skin.
const CHANGES_PARAMETERS: &str = "SetParameter";

/// Takes the character library's skins and items that no look in `files`
/// uses out of `files`, and lists only what's left in its catalogue and
/// base manifests. Returns each file left out and its size. Does nothing
/// without a library, or when no look is found (a game whose characters
/// are all made by scripts).
pub(crate) fn leave_out_unused_character_parts(
    root: &Path,
    files: &mut Vec<PackFile>,
) -> Vec<(String, u64)> {
    let (library, _, _) = Library::read(&root.join(LIBRARY_FOLDER));
    if library.bases.is_empty() {
        return Vec::new();
    }
    let mut looks = looks_in(files);
    looks.extend(library.presets.values().cloned());
    if looks.is_empty() {
        return Vec::new();
    }
    let scripts: Vec<&str> = files
        .iter()
        .filter(|file| is_script(&file.name))
        .filter_map(|file| std::str::from_utf8(&file.contents).ok())
        .collect();
    let every_skin = scripts
        .iter()
        .any(|source| source.contains(CHANGES_PARAMETERS));

    // What the looks use, as paths in the library.
    let mut skins: BTreeSet<String> = BTreeSet::new();
    let mut items: BTreeSet<String> = BTreeSet::new();
    for look in &looks {
        items.extend(look.items.iter().map(|worn| worn.id.clone()));
        let Ok(resolved) = axcenity_avatar::resolve(&library, look) else {
            continue;
        };
        items.extend(resolved.parts.iter().filter_map(|part| part.item.clone()));
        skins.extend(resolved.colour_maps.into_values());
        skins.extend(resolved.colour_blends.into_values().map(|(path, _)| path));
    }
    items.extend(
        library
            .items
            .keys()
            .filter(|id| scripts.iter().any(|source| source.contains(id.as_str())))
            .cloned(),
    );

    // The files the kept bases and items need, which nothing leaves out.
    let mut needed: BTreeSet<String> = BTreeSet::new();
    let mut unused: BTreeSet<String> = BTreeSet::new();
    let mut manifests: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, base) in &library.bases {
        let mut own = vec![base.model.file.as_str()];
        own.extend(base.model.regions_map.as_deref());
        needed.extend(own.into_iter().filter_map(|file| library.path_of(id, file)));
        let mut kept = Vec::new();
        for map in &base.material_maps {
            let Some(path) = library.path_of(id, &map.colour_map) else {
                continue;
            };
            if every_skin || skins.contains(&path) {
                needed.insert(path);
                kept.push(map.colour_map.clone());
            } else {
                unused.insert(path);
            }
        }
        if let Some(manifest) = library.manifest_path(id) {
            manifests.insert(manifest.to_owned(), kept);
        }
    }
    for (id, item) in &library.items {
        let mut paths: Vec<String> = item_files(item)
            .into_iter()
            .filter_map(|file| library.path_of(id, file))
            .collect();
        paths.extend(library.manifest_path(id).map(str::to_owned));
        if items.contains(id) {
            needed.extend(paths);
        } else {
            unused.extend(paths);
        }
    }
    let left_out: BTreeSet<String> = unused
        .difference(&needed)
        .map(|path| format!("{LIBRARY_FOLDER}/{path}"))
        .collect();
    if left_out.is_empty() {
        return Vec::new();
    }

    let mut report = Vec::new();
    files.retain(|file| {
        let out = left_out.contains(&file.name);
        if out {
            report.push((file.name.clone(), file.contents.len() as u64));
        }
        !out
    });
    for file in files.iter_mut() {
        let Some(path) = file
            .name
            .strip_prefix(LIBRARY_FOLDER)
            .and_then(|p| p.strip_prefix('/'))
        else {
            continue;
        };
        if path == "catalogue.json" {
            rewrite(file, |catalogue| {
                keep_listed(catalogue, "items", |entry| {
                    entry["id"].as_str().is_some_and(|id| items.contains(id))
                })
            });
        } else if let Some(kept) = manifests.get(path) {
            rewrite(file, |base| {
                keep_listed(base, "material_maps", |map| {
                    map["colour_map"]
                        .as_str()
                        .is_some_and(|colour_map| kept.iter().any(|k| k == colour_map))
                })
            });
        }
    }
    report.sort();
    report
}

/// The files an item names: what a project copies for it
/// ([`crate::character_library`]).
pub(crate) fn item_files(item: &ItemManifest) -> Vec<&str> {
    let groom = item.groom.as_ref();
    item.model
        .iter()
        .chain(groom.and_then(|groom| groom.cards.as_ref()))
        .chain(groom.and_then(|groom| groom.mesh.as_ref()))
        .map(|model| model.file.as_str())
        .chain(groom.and_then(|groom| groom.strands.as_deref()))
        .chain(item.thumbnail.as_deref())
        // What it hides when worn (ADR-0045).
        .chain(item.cover_map.as_deref())
        .chain(item.variants.iter().filter_map(|v| v.thumbnail.as_deref()))
        .collect()
}

/// Every look in `files`: the `Data` of each AvatarLook in the world, the
/// levels and the prefabs, and each `*.character.json`. One that doesn't
/// read is skipped.
fn looks_in(files: &[PackFile]) -> Vec<Description> {
    let mut looks = Vec::new();
    for file in files {
        let name = &file.name;
        let Ok(text) = std::str::from_utf8(&file.contents) else {
            continue;
        };
        if name.ends_with(".character.json") {
            looks.extend(Description::from_json(text).ok());
        } else if (name == crate::WORLD_FILE
            || (name.ends_with(".json")
                && (name.starts_with("levels/") || name.ends_with(".prefab.json"))))
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(text)
        {
            collect_looks(&value, &mut looks);
        }
    }
    looks
}

/// The looks held by `value`'s Instances, at any depth.
fn collect_looks(value: &serde_json::Value, looks: &mut Vec<Description>) {
    match value {
        serde_json::Value::Object(object) => {
            let class = object.get("class").and_then(|class| class.as_str());
            if class.is_some_and(|class| LOOK_CLASSES.contains(&class)) {
                let data = object
                    .get("properties")
                    .and_then(|properties| properties.get("Data"))
                    .and_then(|data| data.as_str());
                looks.extend(data.and_then(|data| Description::from_json(data).ok()));
            }
            for child in object.values() {
                collect_looks(child, looks);
            }
        }
        serde_json::Value::Array(list) => {
            for child in list {
                collect_looks(child, looks);
            }
        }
        _ => {}
    }
}

fn is_script(name: &str) -> bool {
    name.ends_with(".lua") || name.ends_with(".luau")
}

/// Replaces `file`'s JSON with what `change` makes of it; a file that
/// doesn't read stays as it is.
fn rewrite(file: &mut PackFile, change: impl FnOnce(&mut serde_json::Value)) {
    let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&file.contents) else {
        return;
    };
    change(&mut value);
    if let Ok(text) = serde_json::to_vec_pretty(&value) {
        file.contents = text;
    }
}

/// Keeps the entries of `value[key]` that `keep` says to.
fn keep_listed(
    value: &mut serde_json::Value,
    key: &str,
    keep: impl Fn(&serde_json::Value) -> bool,
) {
    if let Some(list) = value.get_mut(key).and_then(|list| list.as_array_mut()) {
        list.retain(|entry| keep(entry));
    }
}

#[cfg(test)]
mod tests {
    use axcenity_platform::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::{PackOptions, pack_game_reporting, unpack_game};

    fn temp(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-character-trim-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The Arena packed as Build Game packs it, and unpacked.
    fn built(project: &Path, out: &Path) -> crate::PackReport {
        let options = PackOptions {
            used_character_parts_only: true,
            ..PackOptions::default()
        };
        let (game, report) = pack_game_reporting(project, options).unwrap();
        unpack_game(&game, out).unwrap();
        report
    }

    /// The Arena's look as the game's library resolves it.
    fn resolved_look(project: &Path) -> axcenity_avatar::Resolved {
        let (library, _, problems) = Library::read(&project.join(LIBRARY_FOLDER));
        assert!(problems.is_empty(), "{problems:?}");
        let prefab = fs::read(project.join(crate::DEFAULT_CHARACTER_PREFAB_PATH)).unwrap();
        let files = [PackFile {
            name: "assets/prefabs/Character.prefab.json".to_owned(),
            contents: prefab,
            modified: 0,
        }];
        let looks = looks_in(&files);
        assert_eq!(looks.len(), 1, "the Character prefab's AvatarLook");
        axcenity_avatar::resolve(&library, &looks[0]).unwrap()
    }

    /// A game gets the skins and items its looks use, its library lists no
    /// more, and its character resolves as the project's does.
    #[test]
    fn a_built_game_has_only_the_skins_and_items_its_looks_use() {
        let parent = temp("arena");
        let project = crate::create_project_from_sample(
            &parent,
            "Arena",
            &axcenity_samples::project("arena"),
        )
        .unwrap();
        let game = parent.join("game");
        let report = built(&project, &game);

        let before = resolved_look(&project);
        let after = resolved_look(&game);
        assert_eq!(after.colour_maps, before.colour_maps);
        assert_eq!(after.colour_blends, before.colour_blends);
        let worn = |resolved: &axcenity_avatar::Resolved| -> Vec<Option<String>> {
            resolved
                .parts
                .iter()
                .map(|part| part.item.clone())
                .collect()
        };
        assert_eq!(worn(&after), worn(&before));
        assert!(after.problems.is_empty(), "{:?}", after.problems);

        let (library, _, _) = Library::read(&game.join(LIBRARY_FOLDER));
        assert!(library.validate().is_empty(), "{:?}", library.validate());
        let base = library.base("axcenity/human").unwrap();
        let skins: BTreeSet<String> = base
            .material_maps
            .iter()
            .map(|map| library.path_of("axcenity/human", &map.colour_map).unwrap())
            .collect();
        let mut used: BTreeSet<String> = after.colour_maps.values().cloned().collect();
        used.extend(after.colour_blends.values().map(|(path, _)| path.clone()));
        assert_eq!(skins, used, "the base lists only the skins that shipped");
        for skin in &skins {
            assert!(game.join(LIBRARY_FOLDER).join(skin).is_file(), "{skin}");
        }
        // The body type's other underwear isn't worn, so it's left out.
        assert!(library.item("makehuman/sports-bra").is_none());
        assert!(library.item("makehuman/male-casualsuit01-shirt").is_some());
        let skins_folder = game.join(LIBRARY_FOLDER).join("human/skins");
        assert_eq!(fs::read_dir(&skins_folder).unwrap().count(), skins.len());
        assert!(report.unused_character_parts.len() >= 20, "{report:?}");
        assert!(
            report
                .unused_character_parts
                .iter()
                .all(|(path, _)| !game.join(path).exists()),
            "nothing left out is in the game"
        );
        let _ = fs::remove_dir_all(&parent);
    }

    /// A script that changes a look's parameters keeps every skin, and an
    /// item a script names by ID ships.
    #[test]
    fn what_scripts_may_ask_for_ships() {
        let parent = temp("scripts");
        let project = crate::create_project_from_sample(
            &parent,
            "Arena",
            &axcenity_samples::project("arena"),
        )
        .unwrap();
        fs::write(
            project.join("scripts/Looks.server.lua"),
            "local look = Instance.new(\"AvatarLook\")\n\
             look:SetParameter(\"age\", 1)\n\
             look:SetItem(\"underwear_top\", \"makehuman/sports-bra\")\n",
        )
        .unwrap();
        let game = parent.join("game");
        built(&project, &game);
        let (shipped, _, _) = Library::read(&project.join(LIBRARY_FOLDER));
        let (library, _, _) = Library::read(&game.join(LIBRARY_FOLDER));
        let base = |library: &Library| library.base("axcenity/human").unwrap().material_maps.len();
        assert_eq!(base(&library), base(&shipped));
        assert!(library.item("makehuman/sports-bra").is_some());
        // Nothing names the briefs that go with it.
        assert!(library.item("makehuman/sports-briefs").is_none());
        let _ = fs::remove_dir_all(&parent);
    }

    /// Without the option (the Development profile, `pack_game`) the whole
    /// library ships.
    #[test]
    fn without_the_option_everything_ships() {
        let parent = temp("whole");
        let project = crate::create_project_from_sample(
            &parent,
            "Arena",
            &axcenity_samples::project("arena"),
        )
        .unwrap();
        let (_, report) = pack_game_reporting(&project, PackOptions::default()).unwrap();
        assert!(report.unused_character_parts.is_empty());
        let _ = fs::remove_dir_all(&parent);
    }
}
