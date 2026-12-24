use super::*;
use crate::character_library::same_contents;
use axcenity_avatar::{Description, ItemManifest, WornItem};

const HUMAN: &str = "axcenity/human";
const HAIR: &str = "makehuman/hair-short02";
const HAIR_FOLDER: &str = "human/hair/short02";
const MANIFEST: &str = "human/hair/short02/HairShort02.item.json";
const GROOM: &str = "human/hair/short02/HairShort02.groom";
const MODEL: &str = "human/hair/short02/HairShort02.glb";

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters")
}

fn temp(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-character-refresh-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A project whose character wears the short hairstyle, copied from the
/// engine's library as it is today.
fn project(name: &str) -> PathBuf {
    let project = temp(name);
    let mut description = Description::new("Ada", HUMAN);
    description.items.push(WornItem::new(HAIR));
    add_character_packages_for(&project, &shipped(), &[&description]).unwrap();
    project
}

/// An engine library holding only the short hairstyle (its catalogue
/// names the rest, which doesn't read and is left out), whose versions
/// file lists `older` as shipped versions of their paths.
fn engine(name: &str, older: &[(&str, &[u8])]) -> PathBuf {
    let engine = temp(name);
    fs::copy(
        shipped().join("catalogue.json"),
        engine.join("catalogue.json"),
    )
    .unwrap();
    fs::create_dir_all(engine.join(HAIR_FOLDER)).unwrap();
    for entry in fs::read_dir(shipped().join(HAIR_FOLDER)).unwrap() {
        let entry = entry.unwrap();
        fs::copy(
            entry.path(),
            engine.join(HAIR_FOLDER).join(entry.file_name()),
        )
        .unwrap();
    }
    let mut versions = String::new();
    for (path, bytes) in older {
        let file = engine.join("older");
        fs::write(&file, bytes).unwrap();
        versions += &format!("{} {path}\n", blob_id(&file).unwrap());
        fs::remove_file(file).unwrap();
    }
    fs::write(engine.join(SHIPPED_VERSIONS_FILE), versions).unwrap();
    engine
}

/// The hairstyle's manifest as an engine before the strand files wrote it.
fn manifest_without_strands() -> (String, String) {
    let text = fs::read_to_string(shipped().join(MANIFEST)).unwrap();
    let older = text.replacen("\"strands\": \"HairShort02.groom\",", "", 1);
    assert_ne!(older, text);
    (text, older)
}

fn library_of(project: &Path) -> PathBuf {
    project.join(CHARACTER_LIBRARY_PATH)
}

/// A project copied before the hairstyles had strand files gets them and
/// the newer manifest, and nothing it didn't hold; its own files stay.
#[test]
fn an_older_copy_of_a_shipped_package_is_brought_up_to_date() {
    let project = project("older");
    let root = library_of(&project);
    let (current, older) = manifest_without_strands();
    let engine = engine("older-engine", &[(MANIFEST, older.as_bytes())]);
    fs::remove_file(root.join(GROOM)).unwrap();
    fs::write(root.join(MANIFEST), &older).unwrap();
    fs::write(root.join(HAIR_FOLDER).join("Mine.txt"), "the project's own").unwrap();
    let (before, _, _) = Library::read(&root);

    let refresh = refresh_character_packages_from(&project, &engine).unwrap();
    assert_eq!(refresh.updated, [HAIR]);
    assert!(
        refresh.kept.is_empty() && refresh.moved.is_empty(),
        "{refresh:?}"
    );
    assert!(same_contents(&engine.join(GROOM), &root.join(GROOM)));
    assert_eq!(fs::read_to_string(root.join(MANIFEST)).unwrap(), current);
    assert!(root.join(HAIR_FOLDER).join("Mine.txt").is_file());
    // What it replaced is kept, to be put back.
    let backup = refresh.backup.clone().expect("it replaced files");
    assert!(backup.starts_with(project.join(CHARACTER_UPDATES_FOLDER)));
    assert_eq!(fs::read_to_string(backup.join(MANIFEST)).unwrap(), older);
    assert!(backup.join("catalogue.json").is_file());
    assert!(!backup.join(GROOM).exists(), "nothing was there to keep");
    let (after, _, _) = Library::read(&root);
    assert_eq!(after.items.len(), before.items.len(), "nothing added");
    assert_eq!(after.bases.len(), before.bases.len());
    // Nothing is left half written beside the files.
    let parts: Vec<_> = fs::read_dir(root.join(HAIR_FOLDER))
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .ends_with(".refresh-part")
        })
        .collect();
    assert!(parts.is_empty());
    // A second time changes nothing.
    let again = refresh_character_packages_from(&project, &engine).unwrap();
    assert!(again.is_empty(), "{again:?}");
    let _ = fs::remove_dir_all(&project);
    let _ = fs::remove_dir_all(&engine);
}

/// A manifest a person changed keeps its package as it is, and a model a
/// person changed is kept while the rest is brought up to date. Both are
/// named.
#[test]
fn files_a_person_changed_are_kept_and_named() {
    let project = project("edited");
    let root = library_of(&project);
    let (_, older) = manifest_without_strands();
    let engine = engine("edited-engine", &[(MANIFEST, older.as_bytes())]);

    // Their own label: not a version the engine shipped.
    let theirs = older.replacen("Short and tousled", "My hair", 1);
    fs::write(root.join(MANIFEST), &theirs).unwrap();
    fs::remove_file(root.join(GROOM)).unwrap();
    let refresh = refresh_character_packages_from(&project, &engine).unwrap();
    assert_eq!(refresh.kept, [MANIFEST]);
    assert!(refresh.updated.is_empty());
    assert_eq!(fs::read_to_string(root.join(MANIFEST)).unwrap(), theirs);
    assert!(!root.join(GROOM).exists(), "its package is left whole");

    // An older manifest, with a model they changed.
    fs::write(root.join(MANIFEST), &older).unwrap();
    let mut model = fs::read(root.join(MODEL)).unwrap();
    model.extend_from_slice(b"    ");
    fs::write(root.join(MODEL), &model).unwrap();
    let refresh = refresh_character_packages_from(&project, &engine).unwrap();
    assert_eq!(refresh.updated, [HAIR]);
    assert_eq!(refresh.kept, [MODEL]);
    assert_eq!(fs::read(root.join(MODEL)).unwrap(), model);
    assert!(root.join(GROOM).is_file());
    let _ = fs::remove_dir_all(&project);
    let _ = fs::remove_dir_all(&engine);
}

/// A file moved elsewhere in the project (by hand or Organize) isn't
/// copied back beside the manifest as a second copy.
#[test]
fn a_moved_file_is_not_copied_again() {
    let project = project("moved");
    let root = library_of(&project);
    let (_, older) = manifest_without_strands();
    let engine = engine("moved-engine", &[(MANIFEST, older.as_bytes())]);
    fs::write(root.join(MANIFEST), &older).unwrap();
    let elsewhere = project.join("assets/textures/hair");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::rename(root.join(MODEL), elsewhere.join("HairShort02.glb")).unwrap();
    fs::remove_file(root.join(GROOM)).unwrap();

    let refresh = refresh_character_packages_from(&project, &engine).unwrap();
    assert_eq!(refresh.moved, [MODEL]);
    assert!(!root.join(MODEL).exists());
    assert!(root.join(GROOM).is_file(), "what wasn't moved still comes");
    let _ = fs::remove_dir_all(&project);
    let _ = fs::remove_dir_all(&engine);
}

/// An outfit the engine no longer ships brings in the pieces that replace
/// it (their `replaces`), so the character can wear today's fits.
#[test]
fn the_pieces_replacing_an_outfit_the_engine_dropped_come_in() {
    let (whole, _, _) = Library::read(&shipped());
    let (piece, old) = whole
        .items
        .iter()
        .find_map(|(id, item)| item.replaces.first().map(|old| (id.clone(), old.clone())))
        .expect("a shipped item replaces an outfit");
    assert!(whole.item(&old).is_none());

    // The project holds the old outfit, as an older engine copied it.
    let project = project("replaced");
    let root = library_of(&project);
    let mut outfit: ItemManifest = whole.item(&piece).unwrap().clone();
    outfit.id = old.clone();
    outfit.replaces.clear();
    let path = "human/wardrobe/old-outfit/OldOutfit.item.json";
    fs::create_dir_all(root.join("human/wardrobe/old-outfit")).unwrap();
    fs::write(root.join(path), outfit.to_json()).unwrap();
    let (mut library, _, _) = Library::read(&root);
    library.add_item(path, outfit);
    fs::write(
        root.join("catalogue.json"),
        Catalogue::of(&library).to_json(),
    )
    .unwrap();

    let refresh = refresh_character_packages_from(&project, &shipped()).unwrap();
    assert!(refresh.updated.contains(&piece), "{refresh:?}");
    let (after, _, _) = Library::read(&root);
    assert!(after.item(&piece).is_some());
    assert!(after.item(&old).is_some(), "the old outfit stays");
    let _ = fs::remove_dir_all(&project);
}

/// The blob ID is git's (`git hash-object`).
#[test]
fn a_blob_id_is_gits() {
    let folder = temp("blob");
    let file = folder.join("hello");
    fs::write(&file, "hello\n").unwrap();
    assert_eq!(
        blob_id(&file).unwrap(),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
    let _ = fs::remove_dir_all(&folder);
}

/// The engine's versions file lists every file of the shipped library at
/// its current version (`shipped_versions.py` was run after the last
/// change).
#[test]
fn the_shipped_versions_list_the_current_files() {
    let versions = shipped_versions(&shipped());
    let (library, _, _) = Library::read(&shipped());
    let mut missing = Vec::new();
    for (id, item) in &library.items {
        let manifest = library.manifest_path(id).unwrap().to_owned();
        let files = crate::character_trim::item_files(item)
            .into_iter()
            .filter_map(|file| library.path_of(id, file));
        for path in std::iter::once(manifest).chain(files) {
            let file = shipped().join(&path);
            if !file.is_file() {
                continue;
            }
            let blob = blob_id(&file).unwrap();
            if !versions
                .get(&path)
                .is_some_and(|known| known.contains(&blob))
            {
                missing.push(path);
            }
        }
    }
    assert!(
        missing.is_empty(),
        "these character library files changed without their new version in \
         assets/characters/shipped-versions.txt, so a project holding that version \
         would count it as the person's own and never be refreshed again. Run \
         `python assets/characters/shipped_versions.py` (in a full clone) and commit \
         the list: {missing:?}"
    );
}

/// A tool: what opening the project in `AXCENITY_REFRESH_PROJECT` (a
/// copy, since it is written to) in the editor does.
#[test]
#[ignore = "tool: AXCENITY_REFRESH_PROJECT=<copy of a project> -- --ignored refresh_a_project"]
fn refresh_a_project() {
    let Some(project) = std::env::var_os("AXCENITY_REFRESH_PROJECT") else {
        eprintln!("skipped: set AXCENITY_REFRESH_PROJECT");
        return;
    };
    let refresh = refresh_character_packages_from(Path::new(&project), &shipped()).unwrap();
    eprintln!("brought up to date: {:?}", refresh.updated);
    eprintln!("kept as changed: {:?}", refresh.kept);
    eprintln!("moved, not copied: {:?}", refresh.moved);
}
