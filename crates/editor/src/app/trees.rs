//! Insert > Tree (foliage plan T5): a tree grown from a recipe, drawn as a
//! MeshPart. The recipe (`.axtree`) and the model grown from it (`.glb`,
//! with its simpler copies as `_LOD1` and `_LOD2` objects) are written into
//! the project's `assets/trees/` the first time, so the tree loads, cooks,
//! scatters and packs as any model does. The Tree Studio tab
//! (`tree_studio.rs`, T5b) edits a recipe and grows its model again live;
//! a recipe edited by hand grows a new model the next time a tree of it is
//! inserted.

use std::path::{Path, PathBuf};
use std::time::Instant;

use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::tree::{self, Preset, Tree, TreeRecipe, textures};

use super::*;
use crate::tree_studio::{
    GrowStats, Grown, PICTURE_SIZE, Picture, Subject, TreeAction, TreeDocument, model_of,
    species_named, street_species, street_stem,
};

pub(crate) use crate::tree_studio::TREES_FOLDER;

/// The bark and leaf maps the built-in looks name, by their path relative
/// to the trees folder (`assets/trees/textures/README.md`).
const TEXTURES: [(&str, &[u8]); 58] = [
    (
        textures::OAK_BARK,
        include_bytes!("../../../../assets/trees/textures/bark_oak_color.jpg"),
    ),
    (
        textures::OAK_BARK_NORMAL,
        include_bytes!("../../../../assets/trees/textures/bark_oak_normal.jpg"),
    ),
    (
        textures::OAK_BARK_ORM,
        include_bytes!("../../../../assets/trees/textures/bark_oak_orm.jpg"),
    ),
    (
        textures::PINE_BARK,
        include_bytes!("../../../../assets/trees/textures/bark_pine_color.jpg"),
    ),
    (
        textures::PINE_BARK_NORMAL,
        include_bytes!("../../../../assets/trees/textures/bark_pine_normal.jpg"),
    ),
    (
        textures::PINE_BARK_ORM,
        include_bytes!("../../../../assets/trees/textures/bark_pine_orm.jpg"),
    ),
    (
        textures::BIRCH_BARK,
        include_bytes!("../../../../assets/trees/textures/bark_birch_color.jpg"),
    ),
    (
        textures::BIRCH_BARK_NORMAL,
        include_bytes!("../../../../assets/trees/textures/bark_birch_normal.jpg"),
    ),
    (
        textures::BIRCH_BARK_ORM,
        include_bytes!("../../../../assets/trees/textures/bark_birch_orm.jpg"),
    ),
    (
        textures::MOSSY_BARK,
        include_bytes!("../../../../assets/trees/textures/bark_mossy_color.jpg"),
    ),
    (
        textures::MOSSY_BARK_NORMAL,
        include_bytes!("../../../../assets/trees/textures/bark_mossy_normal.jpg"),
    ),
    (
        textures::MOSSY_BARK_ORM,
        include_bytes!("../../../../assets/trees/textures/bark_mossy_orm.jpg"),
    ),
    (
        textures::SMOOTH_BARK,
        include_bytes!("../../../../assets/trees/textures/bark_smooth_color.jpg"),
    ),
    (
        textures::SMOOTH_BARK_NORMAL,
        include_bytes!("../../../../assets/trees/textures/bark_smooth_normal.jpg"),
    ),
    (
        textures::SMOOTH_BARK_ORM,
        include_bytes!("../../../../assets/trees/textures/bark_smooth_orm.jpg"),
    ),
    (
        textures::BROAD_SPRAYS,
        include_bytes!("../../../../assets/trees/textures/leaves_broad_sprays.png"),
    ),
    (
        textures::BROAD_SPRAYS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_broad_sprays_normal.jpg"),
    ),
    (
        textures::BROAD_SPRAYS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_broad_sprays_orm.jpg"),
    ),
    (
        textures::BROAD_SPRAYS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_broad_sprays_paint.png"),
    ),
    (
        textures::OAK_SHOOTS,
        include_bytes!("../../../../assets/trees/textures/leaves_oak_shoots.png"),
    ),
    (
        textures::OAK_SHOOTS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_oak_shoots_normal.jpg"),
    ),
    (
        textures::OAK_SHOOTS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_oak_shoots_orm.jpg"),
    ),
    (
        textures::OAK_SHOOTS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_oak_shoots_paint.png"),
    ),
    (
        textures::BIRCH_SHOOTS,
        include_bytes!("../../../../assets/trees/textures/leaves_birch_shoots.png"),
    ),
    (
        textures::BIRCH_SHOOTS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_birch_shoots_normal.jpg"),
    ),
    (
        textures::BIRCH_SHOOTS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_birch_shoots_orm.jpg"),
    ),
    (
        textures::BIRCH_SHOOTS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_birch_shoots_paint.png"),
    ),
    (
        textures::MAPLE_SPRAYS,
        include_bytes!("../../../../assets/trees/textures/leaves_maple_sprays.png"),
    ),
    (
        textures::MAPLE_SPRAYS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_maple_sprays_normal.jpg"),
    ),
    (
        textures::MAPLE_SPRAYS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_maple_sprays_orm.jpg"),
    ),
    (
        textures::MAPLE_SPRAYS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_maple_sprays_paint.png"),
    ),
    (
        textures::SHRUB_SHOOTS,
        include_bytes!("../../../../assets/trees/textures/leaves_shrub_shoots.png"),
    ),
    (
        textures::SHRUB_SHOOTS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_shrub_shoots_normal.jpg"),
    ),
    (
        textures::SHRUB_SHOOTS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_shrub_shoots_orm.jpg"),
    ),
    (
        textures::SHRUB_SHOOTS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_shrub_shoots_paint.png"),
    ),
    (
        textures::SMALL_SPRAYS,
        include_bytes!("../../../../assets/trees/textures/leaves_small_sprays.png"),
    ),
    (
        textures::SMALL_SPRAYS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_small_sprays_normal.jpg"),
    ),
    (
        textures::SMALL_SPRAYS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_small_sprays_orm.jpg"),
    ),
    (
        textures::SMALL_SPRAYS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_small_sprays_paint.png"),
    ),
    (
        textures::WILLOW_SPRAYS,
        include_bytes!("../../../../assets/trees/textures/leaves_willow_sprays.png"),
    ),
    (
        textures::WILLOW_SPRAYS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_willow_sprays_normal.jpg"),
    ),
    (
        textures::WILLOW_SPRAYS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_willow_sprays_orm.jpg"),
    ),
    (
        textures::WILLOW_SPRAYS_PAINT,
        include_bytes!("../../../../assets/trees/textures/leaves_willow_sprays_paint.png"),
    ),
    (
        textures::AUTUMN_SPRAYS,
        include_bytes!("../../../../assets/trees/textures/leaves_autumn_sprays.png"),
    ),
    (
        textures::AUTUMN_SPRAYS_NORMAL,
        include_bytes!("../../../../assets/trees/textures/leaves_autumn_sprays_normal.jpg"),
    ),
    (
        textures::AUTUMN_SPRAYS_ORM,
        include_bytes!("../../../../assets/trees/textures/leaves_autumn_sprays_orm.jpg"),
    ),
    (
        textures::PINE_NEEDLES,
        include_bytes!("../../../../assets/trees/textures/needles_pine.png"),
    ),
    (
        textures::PINE_NEEDLES_NORMAL,
        include_bytes!("../../../../assets/trees/textures/needles_pine_normal.jpg"),
    ),
    (
        textures::PINE_NEEDLES_ORM,
        include_bytes!("../../../../assets/trees/textures/needles_pine_orm.jpg"),
    ),
    (
        textures::PINE_NEEDLES_PAINT,
        include_bytes!("../../../../assets/trees/textures/needles_pine_paint.png"),
    ),
    (
        textures::LONG_PINE_NEEDLES,
        include_bytes!("../../../../assets/trees/textures/needles_pine_long.png"),
    ),
    (
        textures::LONG_PINE_NEEDLES_NORMAL,
        include_bytes!("../../../../assets/trees/textures/needles_pine_long_normal.jpg"),
    ),
    (
        textures::LONG_PINE_NEEDLES_ORM,
        include_bytes!("../../../../assets/trees/textures/needles_pine_long_orm.jpg"),
    ),
    (
        textures::LONG_PINE_NEEDLES_PAINT,
        include_bytes!("../../../../assets/trees/textures/needles_pine_long_paint.png"),
    ),
    (
        textures::SPRUCE_NEEDLES,
        include_bytes!("../../../../assets/trees/textures/needles_spruce.png"),
    ),
    (
        textures::SPRUCE_NEEDLES_NORMAL,
        include_bytes!("../../../../assets/trees/textures/needles_spruce_normal.jpg"),
    ),
    (
        textures::SPRUCE_NEEDLES_ORM,
        include_bytes!("../../../../assets/trees/textures/needles_spruce_orm.jpg"),
    ),
    (
        textures::SPRUCE_NEEDLES_PAINT,
        include_bytes!("../../../../assets/trees/textures/needles_spruce_paint.png"),
    ),
];

/// The built-in bark or leaf map at `file` (relative to the trees folder),
/// if it is one: the debris baker reads the bark (`app/debris.rs`).
pub(super) fn tree_texture_bytes(file: &str) -> Option<&'static [u8]> {
    TEXTURES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, bytes)| *bytes)
}

/// Every version of the built-in maps an editor has shipped, one `name
/// hash` a line (`scripts/tree-texture-history.py`).
const SHIPPED: &str = include_str!("../../../../assets/trees/textures/shipped.txt");

/// Whether `list` (as [`SHIPPED`]) has `bytes` as a version of `file`.
fn listed(list: &str, file: &str, bytes: &[u8]) -> bool {
    let name = Path::new(file).file_name().and_then(|n| n.to_str());
    let hash = format!("{:016x}", fnv1a(bytes));
    list.lines()
        .filter_map(|line| line.split_once(' '))
        .any(|(shipped, h)| Some(shipped) == name && h == hash)
}

/// Writes the built-in maps `recipe` names that `folder` doesn't have yet,
/// or has only as an older editor wrote them (so a project made before a
/// picture was redone gets the new one; a map someone replaced or painted
/// over is kept), and says how the model links them.
fn texture_maps(folder: &Path, recipe: &TreeRecipe) -> Result<Vec<(String, MaterialMaps)>, String> {
    texture_maps_shipped(folder, recipe, SHIPPED)
}

/// [`texture_maps`], with `shipped` the list of versions an editor wrote.
fn texture_maps_shipped(
    folder: &Path,
    recipe: &TreeRecipe,
    shipped: &str,
) -> Result<Vec<(String, MaterialMaps)>, String> {
    let write = |file: &Option<String>| -> Result<(), String> {
        let Some(file) = file else { return Ok(()) };
        let path = folder.join(file);
        let Some((_, bytes)) = TEXTURES.iter().find(|(name, _)| name == file) else {
            return Ok(());
        };
        if let Ok(there) = std::fs::read(&path)
            && (there == *bytes || !listed(shipped, file, &there))
        {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(())
    };
    let mut maps = Vec::new();
    for textures in Tree::textures(recipe) {
        write(&textures.color)?;
        write(&textures.normal)?;
        write(&textures.orm)?;
        let link = |file: Option<String>| file.filter(|file| folder.join(file).exists());
        // One ORM picture is both glTF's occlusion map (red) and its
        // metal-roughness map (green and blue).
        let orm = link(textures.orm);
        maps.push((
            textures.material,
            MaterialMaps {
                base_color: link(textures.color),
                normal: link(textures.normal),
                metal_rough: orm.clone(),
                occlusion: orm,
                ..MaterialMaps::default()
            },
        ));
    }
    Ok(maps)
}

/// A tree's files in a project, and its model's size in units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TreeFiles {
    /// The model's `MeshId`, relative to the project.
    pub mesh_id: String,
    pub size: Vector3,
    /// Whether the model was grown just now (it was missing, or older than
    /// its recipe).
    pub grown: bool,
}

/// Makes sure `project` has `preset`'s recipe and the model grown from it,
/// and says where the model is. A recipe already there is kept (it may
/// have been edited) and its model grown again when it's newer.
pub(crate) fn tree_files(project: &Path, preset: Preset) -> Result<TreeFiles, String> {
    tree_files_named(project, &preset.file_stem(), || TreeRecipe::preset(preset))
}

/// [`tree_files`] for `preset` at its street size, if it has one.
pub(crate) fn street_tree_files(project: &Path, preset: Preset) -> Result<TreeFiles, String> {
    let recipe = TreeRecipe::street_size(preset)
        .ok_or_else(|| format!("the {} has no street size", preset.name()))?;
    tree_files_named(project, &street_stem(preset), || recipe)
}

/// [`tree_files`] for the recipe `assets/trees/<stem>.axtree`, made by
/// `make` when the project hasn't one.
pub(crate) fn tree_files_named(
    project: &Path,
    stem: &str,
    make: impl FnOnce() -> TreeRecipe,
) -> Result<TreeFiles, String> {
    let folder = project.join(TREES_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let recipe_path = folder.join(format!("{stem}.axtree"));
    let model_path = folder.join(format!("{stem}.glb"));
    let recipe = match std::fs::read_to_string(&recipe_path) {
        Ok(text) => TreeRecipe::from_json(&text).map_err(|e| format!("`{stem}.axtree` {e}"))?,
        Err(_) => {
            let recipe = make();
            std::fs::write(&recipe_path, recipe.to_json()).map_err(|e| e.to_string())?;
            recipe
        }
    };
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let stale = match (modified(&model_path), modified(&recipe_path)) {
        (Some(model), Some(recipe)) => model < recipe,
        _ => true,
    };
    let maps = texture_maps(&folder, &recipe)?;
    let grown = tree::generate(&recipe, 0);
    if stale {
        let glb = tree_glb(&grown, &recipe, &maps);
        std::fs::write(&model_path, glb).map_err(|e| e.to_string())?;
    }
    let size = grown
        .to_model(&recipe)
        .map_err(|e| format!("`{stem}.axtree` grows no tree: {e}"))?
        .size;
    Ok(TreeFiles {
        mesh_id: format!("{TREES_FOLDER}/{stem}.glb"),
        size: Vector3::new(size[0], size[1], size[2]),
        grown: stale,
    })
}

/// What a tree's model names as its writer (glTF's `asset.generator`): the
/// tree generator with its version ([`tree::TREE_GENERATOR_VERSION`]).
const TREE_GENERATOR: &str = "Axcenity Tree Studio";

/// The model file of `tree`, grown from `recipe`, its materials linking
/// `maps`, naming the generator that grew it and the trunk length it was
/// grown at (`Axcenity Tree Studio 50 (trunk 22)`), which
/// [`refresh_old_trees`] keeps.
fn tree_glb(tree: &Tree, recipe: &TreeRecipe, maps: &[(String, MaterialMaps)]) -> Vec<u8> {
    let generator = format!(
        "{TREE_GENERATOR} {} (trunk {})",
        tree::TREE_GENERATOR_VERSION,
        recipe.trunk.length
    );
    axcenity_mesh_edit::write_objects_glb_by(&tree.objects(recipe), maps, &generator)
}

/// The version of the tree generator that grew the model at `path`, if it
/// says ([`tree_glb`]: models an editor wrote before it did say none).
fn grown_by(path: &Path) -> Option<u32> {
    tree_generator_of(path)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The trunk length the model at `path` was grown at, if it says (models
/// written before 2026-12-29 don't).
fn grown_trunk(path: &Path) -> Option<f32> {
    let generator = tree_generator_of(path)?;
    let (_, trunk) = generator.split_once("(trunk ")?;
    trunk
        .strip_suffix(')')?
        .trim()
        .parse()
        .ok()
        .filter(|n: &f32| n.is_finite() && *n > 0.0)
}

/// What follows [`TREE_GENERATOR`] in the model at `path`'s
/// `asset.generator`. Reads only the file's header and its glTF document,
/// not its meshes.
fn tree_generator_of(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    // A .glb: a 12-byte header, then its glTF document's chunk (length,
    // `JSON`, the text).
    let mut head = [0u8; 20];
    file.read_exact(&mut head).ok()?;
    if &head[..4] != b"glTF" || &head[16..20] != b"JSON" {
        return None;
    }
    let length = u32::from_le_bytes(head[12..16].try_into().ok()?) as usize;
    let mut text = vec![0u8; length];
    file.read_exact(&mut text).ok()?;
    let document: serde_json::Value = serde_json::from_slice(&text).ok()?;
    let generator = document.get("asset")?.get("generator")?.as_str()?;
    Some(generator.strip_prefix(TREE_GENERATOR)?.trim().to_owned())
}

/// Every built-in tree recipe an older editor wrote into a project, one
/// `stem hash` a line (`scripts/tree-recipe-history.py`).
const SHIPPED_RECIPES: &str = include_str!("../../../../assets/trees/shipped-recipes.txt");

/// The recipes the editor writes into a project's trees folder itself, by
/// file stem: each species', and the terrain's variants of them.
fn built_in_recipes() -> Vec<(String, TreeRecipe)> {
    Preset::ALL
        .into_iter()
        .map(|preset| (preset.file_stem(), TreeRecipe::preset(preset)))
        .chain(Preset::ALL.into_iter().filter_map(|preset| {
            TreeRecipe::street_size(preset).map(|recipe| (street_stem(preset), recipe))
        }))
        .chain(
            super::terrain::TREE_VARIANTS
                .iter()
                .map(|variant| (variant.stem.to_owned(), variant.recipe())),
        )
        .collect()
}

/// Brings `project`'s built-in trees up to date with this editor, so its
/// planted and scattered trees look as today's species do: a recipe an
/// older editor wrote and nobody has changed since (one
/// [`SHIPPED_RECIPES`] lists) becomes today's, and a built-in recipe's model
/// grown by an older tree generator is grown again. A recipe someone
/// changed, in the Tree Studio or by hand, is kept with its model. Returns
/// each model it wrote (its project path) with its size, or why one
/// couldn't be. Slow (seconds a tree), so the editor runs it on a thread of
/// its own ([`EditorApp::start_tree_refresh`]).
pub(crate) fn refresh_old_trees(project: &Path) -> TreeRefresh {
    refresh_old_trees_listed(project, SHIPPED_RECIPES)
}

/// What [`refresh_old_trees`] did: each model it grew again, or why one
/// couldn't be.
pub(crate) type TreeRefresh = Vec<Result<Refreshed, String>>;

/// A model [`refresh_old_trees`] grew again.
#[derive(Debug)]
pub(crate) struct Refreshed {
    /// Its project path, `assets/trees/<Name>.glb`.
    pub mesh_id: String,
    /// Its box's size and middle, in units ([`axcenity_assets::Model`]).
    pub size: [f32; 3],
    pub center: [f32; 3],
    /// Grown at the trunk length the old model had rather than its
    /// species' own, so the project's trees keep their height.
    pub kept_height: bool,
}

/// [`refresh_old_trees`], with `shipped` the list of recipes editors wrote.
fn refresh_old_trees_listed(project: &Path, shipped: &str) -> TreeRefresh {
    let folder = project.join(TREES_FOLDER);
    let mut written = Vec::new();
    for (stem, recipe) in built_in_recipes() {
        let recipe_path = folder.join(format!("{stem}.axtree"));
        let model_path = folder.join(format!("{stem}.glb"));
        let Ok(there) = std::fs::read(&recipe_path) else {
            continue;
        };
        let json = recipe.to_json();
        let today = there == json.as_bytes();
        if !today && !listed(shipped, &stem, &there) {
            continue;
        }
        let has_model = model_path.is_file();
        if today && (!has_model || grown_by(&model_path) == Some(tree::TREE_GENERATOR_VERSION)) {
            continue;
        }
        if !today && let Err(why) = std::fs::write(&recipe_path, &json) {
            written.push(Err(format!("`{stem}.axtree`: {why}")));
            continue;
        }
        // A recipe with no model yet (opened, never planted) grows when
        // it's planted.
        if !has_model {
            continue;
        }
        // The trees already in the project keep their height: placed
        // ones, a terrain's rules' and painted ones all take theirs from
        // this one model. So it's grown at the trunk length the old one
        // was (its own word for it, or the old recipe's), and a species
        // grown to its real height (the Maple, 2026-12-29) is that tall
        // only in new projects, or once Reset in the Tree Studio.
        let kept = grown_trunk(&model_path).or_else(|| {
            (!today)
                .then(|| std::str::from_utf8(&there).ok())
                .flatten()
                .and_then(|text| TreeRecipe::from_json(text).ok())
                .map(|old| old.trunk.length)
        });
        let mut grow = recipe.clone();
        let kept_height = kept.is_some_and(|kept| (kept - recipe.trunk.length).abs() > 1e-3);
        if let Some(kept) = kept.filter(|_| kept_height) {
            grow.set_height(kept);
        }
        let grown = (|| {
            let maps = texture_maps(&folder, &grow)?;
            let tree = tree::generate(&grow, 0);
            let model = tree.to_model(&grow).map_err(|e| e.to_string())?;
            std::fs::write(&model_path, tree_glb(&tree, &grow, &maps))
                .map_err(|e| e.to_string())?;
            Ok(Refreshed {
                mesh_id: format!("{TREES_FOLDER}/{stem}.glb"),
                size: model.size,
                center: model.center,
                kept_height,
            })
        })();
        written.push(grown.map_err(|why: String| format!("`{stem}`: {why}")));
    }
    written
}

/// `axcenity-editor --grow-trees <project folder> [<name>...]`: grows each
/// named tree's model in the project's trees folder, without a window, as
/// Insert ▸ Nature would: a species (`Oak`, `Dead Tree` or `DeadTree`)
/// writes its recipe the first time, any other name is a recipe already
/// there (`assets/trees/<name>.axtree`), and `<name>=<species>[,seed=<n>]
/// [,height=<units>][,detail=<share>][,bark=<share>][,girth=<share>]
/// [,spread=<share>]` writes `<name>`'s recipe as that species with another
/// seed, its trunk made that long (`TreeRecipe::set_height`: leaves grow
/// by its square root), with every level's triangle budget scaled by `detail`, its
/// bark's corners and rings by `bark`, its trunk's and limbs' thickness by
/// `girth` and the length of the limbs off its trunk by `spread`, unless the
/// recipe there is that already. With no names, every recipe there.
/// A model is grown again only when it's older than its recipe, so a project's build scripts can call this each run. Prints
/// one JSON line a tree: its name, model, size in units, triangles by
/// level of detail (then the stand-in's), its trunk's radius at the ground
/// in units, and whether it was grown now.
pub(crate) const GROW_FLAG: &str = "--grow-trees";

pub(crate) fn grow_trees_from_command_line(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> bool {
    let Some(project) = args.next().map(PathBuf::from) else {
        eprintln!(
            "usage: axcenity-editor {GROW_FLAG} <project folder> [<species> | <recipe> | \
             <name>=<species>[,seed=<n>][,height=<units>][,detail=<share>][,bark=<share>]\
             [,girth=<share>][,spread=<share>]...]"
        );
        return false;
    };
    if !project.is_dir() {
        eprintln!("{GROW_FLAG}: `{}` is not a folder", project.display());
        return false;
    }
    let mut names: Vec<String> = args.map(|a| a.to_string_lossy().into_owned()).collect();
    if names.is_empty() {
        let folder = project.join(TREES_FOLDER);
        let mut found: Vec<String> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != "axtree" {
                    return None;
                }
                Some(path.file_stem()?.to_string_lossy().into_owned())
            })
            .collect();
        found.sort();
        if found.is_empty() {
            eprintln!(
                "{GROW_FLAG}: no recipes in `{}`; name a species",
                folder.display()
            );
            return false;
        }
        names = found;
    }
    let mut all_grown = true;
    for name in names {
        match grow_one(&project, &name) {
            Ok(line) => println!("{line}"),
            Err(error) => {
                eprintln!("{GROW_FLAG}: {name}: {error}");
                all_grown = false;
            }
        }
    }
    all_grown
}

/// The recipe `<species>[,seed=<n>][,height=<units>][,detail=<share>][,bark=<share>]`
/// names (see [`grow_trees_from_command_line`]).
fn recipe_from_spec(spec: &str) -> Result<TreeRecipe, String> {
    let mut parts = spec.split(',');
    let species_name = parts.next().unwrap_or_default();
    let species = species_named(species_name)
        .or_else(|| {
            Preset::ALL
                .into_iter()
                .find(|preset| preset.file_stem().eq_ignore_ascii_case(species_name.trim()))
        })
        .ok_or_else(|| format!("`{species_name}` is not a species"))?;
    let mut recipe = TreeRecipe::preset(species);
    for part in parts {
        let (key, value) = part
            .split_once('=')
            .ok_or_else(|| format!("`{part}` is not key=value"))?;
        let number = |value: &str| {
            value
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0)
                .ok_or_else(|| format!("`{key}` must be a number, not `{value}`"))
        };
        match key.trim() {
            "seed" => recipe.seed = number(value)? as u64,
            "height" => recipe.set_height(number(value)? as f32),
            "detail" => {
                let share = number(value)?;
                let scaled =
                    |triangles: u32| (f64::from(triangles) * share).round().max(1.0) as u32;
                recipe.mesh.triangles = scaled(recipe.mesh.triangles);
                for lod in recipe.mesh.lods.iter_mut().chain(&mut recipe.mesh.proxy) {
                    lod.triangles = scaled(lod.triangles);
                }
            }
            "bark" => {
                // Coarser bark: fewer corners round a limb and rings
                // farther apart, so a tall tree's bark doesn't take its
                // leaves' share of the triangle budget.
                let share = (number(value)? as f32).max(0.05);
                recipe.mesh.radial_per_stud *= share;
                recipe.mesh.segment_length = (recipe.mesh.segment_length / share).clamp(0.2, 8.0);
            }
            "girth" => {
                // Thinner or thicker trunk and limbs (limbs are shares of
                // what they grow on), keeping the same limbs: the
                // thinnest made goes with them.
                let share = (number(value)? as f32).max(0.01);
                recipe.trunk.radius *= share;
                recipe.mesh.min_radius *= share;
                for lod in recipe.mesh.lods.iter_mut().chain(&mut recipe.mesh.proxy) {
                    lod.min_radius *= share;
                }
            }
            "spread" => {
                // A narrower or wider crown: the limbs off the trunk
                // longer or shorter (those beyond are shares of them).
                let share = (number(value)? as f32).max(0.05);
                if let Some(level) = recipe.levels.first_mut() {
                    level.length *= share;
                }
                // (a grown tree's crown itself)
                recipe.growth.crown_width *= share;
            }
            other => {
                return Err(format!(
                    "unknown setting `{other}` (seed, height, detail, bark, girth, spread)"
                ));
            }
        }
    }
    Ok(recipe)
}

/// One tree for [`grow_trees_from_command_line`], as its JSON line.
fn grow_one(project: &Path, name: &str) -> Result<String, String> {
    if let Some((stem, spec)) = name.split_once('=') {
        let stem = stem.trim();
        if stem.is_empty()
            || !stem
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!(
                "`{stem}` can't name a recipe file (letters, digits, _ and -)"
            ));
        }
        let mut recipe = recipe_from_spec(spec)?;
        recipe.name = stem.to_owned();
        let folder = project.join(TREES_FOLDER);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join(format!("{stem}.axtree"));
        let json = recipe.to_json();
        // Written only when it changes, so its model isn't grown again.
        if std::fs::read_to_string(&path).ok().as_deref() != Some(json.as_str()) {
            std::fs::write(&path, json).map_err(|e| e.to_string())?;
        }
        return grow_one(project, stem);
    }
    let species = species_named(name).or_else(|| {
        Preset::ALL
            .into_iter()
            .find(|preset| preset.file_stem().eq_ignore_ascii_case(name.trim()))
    });
    let files = match species {
        Some(preset) => tree_files(project, preset)?,
        None if street_species(name).is_some() => {
            street_tree_files(project, street_species(name).expect("matched"))?
        }
        None => {
            let recipe = project.join(TREES_FOLDER).join(format!("{name}.axtree"));
            if !recipe.is_file() {
                return Err(format!(
                    "not a species, and `{}` isn't there",
                    recipe.display()
                ));
            }
            tree_files_named(project, name, || unreachable!("the recipe is there"))?
        }
    };
    let stem = files
        .mesh_id
        .rsplit('/')
        .next()
        .and_then(|file| file.strip_suffix(".glb"))
        .unwrap_or(name);
    let text = std::fs::read_to_string(project.join(TREES_FOLDER).join(format!("{stem}.axtree")))
        .map_err(|e| e.to_string())?;
    let recipe = TreeRecipe::from_json(&text).map_err(|e| e.to_string())?;
    let tree = tree::generate(&recipe, 0);
    let mut triangles: Vec<usize> = tree.levels.iter().map(|level| level.triangles()).collect();
    triangles.extend(tree.proxy.as_ref().map(|proxy| proxy.triangles()));
    Ok(serde_json::json!({
        "name": stem,
        "mesh": files.mesh_id,
        "size": [files.size.x, files.size.y, files.size.z],
        "triangles": triangles,
        "stand_in": tree.proxy.is_some(),
        "trunk_radius": recipe.trunk.radius,
        "grown": files.grown,
    })
    .to_string())
}

/// The Tree Studio gallery's pictures, in the cache folder.
const PICTURES_FOLDER: &str = "tree-pictures";
/// Bump to draw every gallery picture again (the framing changed).
const PICTURE_VERSION: u32 = 1;

/// A 64-bit FNV-1a hash: stable across builds, so the cache keeps its keys.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Where the gallery keeps `subject`'s picture in `cache`: the file for
/// what it's drawn from now (a species' recipe and the generator's version,
/// a project's tree by its model's save time), and its last picture's,
/// whatever that was drawn from. With the folder it's drawn in, and the
/// model to draw if it's a project's.
struct PictureFiles {
    current: PathBuf,
    last: PathBuf,
    folder: PathBuf,
    model: Option<String>,
}

fn picture_files(
    cache: &Path,
    project: Option<&Path>,
    subject: &Subject,
) -> Result<PictureFiles, String> {
    let (folder, model, what, which) = match subject {
        Subject::Species(preset) => {
            let what = species_drawn_from(*preset);
            let which = format!("species {}", preset.file_stem());
            (cache.join("grown"), None, what, which)
        }
        Subject::Recipe(path) => {
            let project = project.ok_or("no project is open")?;
            let model = model_of(path);
            let written = std::fs::metadata(project.join(&model))
                .and_then(|m| m.modified())
                .map_err(|_| format!("`{model}` isn't saved yet"))?;
            let what = format!("{path}\n{written:?}\n{}", project.display());
            let which = format!("recipe {path}\n{}", project.display());
            (project.to_owned(), Some(model), what, which)
        }
    };
    Ok(PictureFiles {
        current: cache.join(format!("{}.png", key(what))),
        last: cache.join(format!("last-{}.png", key(which))),
        folder,
        model,
    })
}

/// What a species' picture is drawn from: the generator's version and its
/// built-in recipe.
fn species_drawn_from(preset: Preset) -> String {
    let recipe = TreeRecipe::preset(preset);
    format!("{}\n{}", tree::TREE_GENERATOR_VERSION, recipe.to_json())
}

/// A picture's key from what it's drawn from. Not by the editor's version:
/// an editor that grows the same tree draws the same picture, so an update
/// keeps them.
fn key(text: String) -> String {
    format!(
        "{:016x}",
        fnv1a(format!("{PICTURE_VERSION}\n{text}").as_bytes())
    )
}

/// The species' gallery pictures that come with the editor, so its first
/// gallery is full at once: one JPEG of cells [`SHIPPED_CELL`] apart, in
/// rows of [`SHIPPED_COLUMNS`], and a line for each, `Stem key`, in the
/// cells' order. A species whose key isn't today's is shown until it's
/// drawn again. `draw_the_shipped_tree_pictures` (an ignored test, on a
/// machine with a GPU) draws them.
const SHIPPED_PICTURES: &[u8] = include_bytes!("../../../../assets/trees/pictures/species.jpg");
const SHIPPED_PICTURE_LIST: &str = include_str!("../../../../assets/trees/pictures/species.txt");
/// Cells a whole number of JPEG blocks across (16 pixels), so one picture
/// doesn't bleed into the next.
const SHIPPED_CELL: (u32, u32) = (256, 304);
const SHIPPED_COLUMNS: u32 = 5;

/// `preset`'s shipped picture in `atlas` (the JPEG's pixels), with whether
/// it's of today's tree, from the list's lines.
fn shipped_picture_in(
    atlas: &image::RgbaImage,
    list: &str,
    preset: Preset,
) -> Option<(Vec<u8>, bool)> {
    let stem = preset.file_stem();
    let (cell, kept) = list
        .lines()
        .enumerate()
        .find_map(|(i, line)| (line.split(' ').next()? == stem).then_some((i as u32, line)))?;
    let kept = kept.split(' ').nth(1).filter(|kept| *kept != "-")?;
    let (width, height) = PICTURE_SIZE;
    let (x, y) = (cell % SHIPPED_COLUMNS, cell / SHIPPED_COLUMNS);
    let (x, y) = (x * SHIPPED_CELL.0, y * SHIPPED_CELL.1);
    if x + width > atlas.width() || y + height > atlas.height() {
        return None;
    }
    let rgba = image::imageops::crop_imm(atlas, x, y, width, height)
        .to_image()
        .into_raw();
    let current = kept == key(species_drawn_from(preset));
    Some((rgba, current))
}

/// `preset`'s picture that came with the editor, as [`shipped_picture_in`].
fn shipped_picture(preset: Preset) -> Option<(Vec<u8>, bool)> {
    static ATLAS: std::sync::OnceLock<Option<image::RgbaImage>> = std::sync::OnceLock::new();
    let atlas = ATLAS.get_or_init(|| {
        image::load_from_memory(SHIPPED_PICTURES)
            .ok()
            .map(|image| image.to_rgba8())
    });
    shipped_picture_in(atlas.as_ref()?, SHIPPED_PICTURE_LIST, preset)
}

/// The picture at `path`, as RGBA rows of [`PICTURE_SIZE`], if it's there.
fn read_picture(path: &Path) -> Option<Vec<u8>> {
    let image = image::load_from_memory(&std::fs::read(path).ok()?)
        .ok()?
        .to_rgba8();
    (image.dimensions() == PICTURE_SIZE).then(|| image.into_raw())
}

/// The picture the gallery has kept of `subject`, at once, with whether
/// it's of the tree as it is now: else it's the last one drawn, shown until
/// the new one is.
pub(crate) fn kept_tree_picture(
    cache: &Path,
    project: Option<&Path>,
    subject: &Subject,
) -> Option<(Vec<u8>, bool)> {
    let files = picture_files(cache, project, subject).ok()?;
    if let Some(rgba) = read_picture(&files.current) {
        return Some((rgba, true));
    }
    // The one that came with the editor if it's of today's tree, else the
    // last one drawn here, else the editor's older one.
    let shipped = match subject {
        Subject::Species(preset) => shipped_picture(*preset),
        Subject::Recipe(_) => None,
    };
    if let Some((rgba, true)) = shipped {
        return Some((rgba, true));
    }
    read_picture(&files.last)
        .map(|rgba| (rgba, false))
        .or(shipped)
}

/// The gallery's picture of `subject` (RGBA rows of [`PICTURE_SIZE`]):
/// from the cache when it's there, else drawn and cached (as its last
/// picture too). A species is grown from its built-in recipe into the
/// cache's own scratch project; a project's tree is drawn from its saved
/// model.
pub(crate) fn tree_picture(
    device: &axcenity_render::wgpu::Device,
    queue: &axcenity_render::wgpu::Queue,
    cache: &Path,
    project: Option<&Path>,
    subject: &Subject,
) -> Result<Vec<u8>, String> {
    let files = picture_files(cache, project, subject)?;
    if let Some(rgba) = read_picture(&files.current) {
        return Ok(rgba);
    }
    let mesh_id = match (subject, files.model) {
        (_, Some(mesh_id)) => mesh_id,
        (Subject::Species(preset), None) => {
            // Its recipe written afresh, so its model is grown again.
            let stem = preset.file_stem();
            let trees = files.folder.join(TREES_FOLDER);
            let _ = std::fs::remove_file(trees.join(format!("{stem}.axtree")));
            let _ = std::fs::remove_file(trees.join(format!("{stem}.glb")));
            tree_files(&files.folder, *preset)?.mesh_id
        }
        (Subject::Recipe(path), None) => model_of(path),
    };
    let rgba = draw_tree_picture(device, queue, &files.folder, &mesh_id)?;
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let (width, height) = PICTURE_SIZE;
    for file in [&files.current, &files.last] {
        let _ = image::save_buffer(file, &rgba, width, height, image::ColorType::Rgba8);
    }
    Ok(rgba)
}

/// The model `mesh_id` of the project in `folder`, alone under the default
/// sky, seen from a little above and to the side, filling a portrait
/// picture of [`PICTURE_SIZE`].
fn draw_tree_picture(
    device: &axcenity_render::wgpu::Device,
    queue: &axcenity_render::wgpu::Queue,
    folder: &Path,
    mesh_id: &str,
) -> Result<Vec<u8>, String> {
    use axcenity_render::TextureRenderer;
    use axcenity_render::glam::Vec3;
    let assets = axcenity_assets::Assets::new(folder);
    let model = assets
        .model_blocking(mesh_id)
        .ok_or_else(|| format!("couldn't load `{mesh_id}`"))?;
    let size = Vec3::from(model.size).max(Vec3::splat(0.1));
    let mut world = World::new();
    let workspace = world.workspace();
    let part = world
        .create(ClassName::MeshPart)
        .map_err(|e| e.to_string())?;
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(mesh_id.to_owned())),
        ("Size", Value::Vector3(Vector3::new(size.x, size.y, size.z))),
        (
            "Position",
            Value::Vector3(Vector3::new(0.0, size.y / 2.0, 0.0)),
        ),
    ] {
        world
            .set_property(part, name, value)
            .map_err(|e| e.to_string())?;
    }
    world
        .set_parent(part, Some(workspace))
        .map_err(|e| e.to_string())?;
    let (width, height) = PICTURE_SIZE;
    let aspect = width as f32 / height as f32;
    let fov: f32 = 30.0;
    let half = (fov.to_radians() / 2.0).tan();
    // Far enough that its height, and its width, fit with a margin.
    let across = size.x.max(size.z);
    let distance = (size.y * 0.56 / half).max(across * 0.56 / (half * aspect)) + across * 0.5;
    let look_at = Vec3::new(0.0, size.y * 0.47, 0.0);
    let camera = axcenity_render::Camera {
        position: look_at + Vec3::new(0.35, 0.12, 1.0).normalize() * distance,
        look_at,
        fov_y_degrees: fov,
    };
    let mut renderer = TextureRenderer::new(device, queue, width, height);
    let mut settled = 0;
    // Drawn until its textures have reached the GPU, then a few more times
    // so temporal anti-aliasing settles.
    for _ in 0..40 {
        let list = axcenity_scene::build_draw_list(&world, &assets, camera);
        renderer
            .render(&list)
            .map_err(|error| format!("couldn't draw the tree: {error:#}"))?;
        // Each frame done before the next: queued unwaited, 40 frames'
        // work piled up (13 GB on a software renderer).
        let _ = device.poll(axcenity_render::wgpu::PollType::wait_indefinitely());
        if renderer.pending_uploads() == 0 {
            settled += 1;
            if settled == 4 {
                break;
            }
        }
    }
    Ok(renderer.read_pixels())
}

/// Grows `recipe` as the model file written beside it in `folder` (the
/// project's trees folder) would be, writing the built-in maps it names
/// there first: the file's bytes, and the model loaded from them, as the
/// scene would load the file. Runs on the Tree Studio's thread.
pub(crate) fn grow(folder: &Path, recipe: &TreeRecipe) -> Result<Grown, String> {
    let started = Instant::now();
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let maps = texture_maps(folder, recipe)?;
    let tree = tree::generate(recipe, 0);
    let glb = tree_glb(&tree, recipe, &maps);
    let model = axcenity_assets::load_model(&glb, folder, axcenity_assets::ModelFormat::Gltf)
        .map_err(|e| format!("it grows no tree: {e}"))?;
    let mut triangles = vec![tree.triangles()];
    triangles.extend(tree.levels.iter().skip(1).map(|level| level.triangles()));
    let stats = GrowStats {
        triangles,
        size: model.size,
        millis: started.elapsed().as_millis(),
    };
    Ok(Grown {
        recipe: recipe.clone(),
        glb,
        model,
        stats,
    })
}

/// The recipe a tree model was grown from, `assets/trees/<Name>.axtree`
/// beside `assets/trees/<Name>.glb`, when the project has it.
pub(crate) fn recipe_of(project: &Path, mesh_id: &str) -> Option<String> {
    let stem = mesh_id
        .strip_prefix(&format!("{TREES_FOLDER}/"))?
        .strip_suffix(".glb")?;
    if stem.contains('/') {
        return None;
    }
    let path = format!("{TREES_FOLDER}/{stem}.axtree");
    project.join(&path).exists().then_some(path)
}

impl EditorApp {
    /// Inserts a tree of the kind open in the Tree Studio (or the species
    /// last picked, an oak at first) in front of the camera, writing its
    /// files into the project first.
    pub(super) fn insert_tree(&mut self, near: Option<InstanceId>) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A tree's model is written into the project: save the project first, then \
                 insert the tree again.",
            );
            return;
        };
        // The open recipe's edits are its trees' own: write them first.
        if self.tree_studio.document.is_some() && !self.save_open_tree() {
            return;
        }
        let files = match &self.tree_studio.document {
            Some(document) => {
                let stem = document
                    .path
                    .rsplit('/')
                    .next()
                    .and_then(|file| file.strip_suffix(".axtree"))
                    .unwrap_or("Tree")
                    .to_owned();
                let recipe = document.recipe.clone();
                tree_files_named(&project, &stem, || recipe)
            }
            None => tree_files(&project, self.tree_studio.species.unwrap_or(Preset::Oak)),
        };
        let files = match files {
            Ok(files) => files,
            Err(err) => {
                self.output
                    .error(format!("Could not write the tree's files: {err}"));
                return;
            }
        };
        if files.grown {
            self.output.info(format!(
                "Grew `{}` from its recipe beside it. Select the tree and press Edit in Tree \
                 Studio to change its size, branches, bark and leaves.",
                files.mesh_id
            ));
        }
        let mut properties = vec![
            ("MeshId", Value::String(files.mesh_id)),
            ("Size", Value::Vector3(files.size)),
            ("Anchored", Value::Bool(true)),
        ];
        // From a shortcut or the command palette with the mouse over the
        // Scene view: on the ground under it (the tools plan's step 11).
        if let Some(spot) = self.viewport.spawn_spot_under_mouse(&self.world) {
            let size = axcenity_render::glam::Vec3::new(files.size.x, files.size.y, files.size.z);
            let at = crate::spawning::center(spot, size, |v| (v * 1000.0).round() / 1000.0 + 0.0);
            properties.push(("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z))));
        }
        self.insert_named(Insertable::Tree, near, "Tree", properties);
    }

    /// Starts bringing the built-in trees of the project in `folder` up to
    /// date, on a thread ([`refresh_old_trees`]).
    pub(super) fn start_tree_refresh(&mut self, folder: &Path) {
        let folder = folder.to_owned();
        let (send, receive) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("tree refresh".to_owned())
            .spawn(move || {
                let _ = send.send(refresh_old_trees(&folder));
            });
        self.tree_refresh = started.is_ok().then_some(receive);
    }

    /// Takes in the trees [`start_tree_refresh`](Self::start_tree_refresh)
    /// grew again once it's done: reads each model again, resizes the trees
    /// drawing it so each keeps its scale, and says so.
    pub(super) fn follow_tree_refresh(&mut self) {
        let Some(receive) = &self.tree_refresh else {
            return;
        };
        let refreshed = match receive.try_recv() {
            Ok(refreshed) => refreshed,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.tree_refresh = None;
        let mut grown = Vec::new();
        let mut kept = Vec::new();
        for result in refreshed {
            match result {
                Ok(refreshed) => {
                    let mesh_id = refreshed.mesh_id;
                    let old = match self.assets.model_slot(&mesh_id) {
                        axcenity_assets::Slot::Ready(model) => Some((model.size, model.center)),
                        _ => None,
                    };
                    self.assets.reload(&mesh_id);
                    if let Some(old) = old {
                        self.resize_trees(&mesh_id, old, (refreshed.size, refreshed.center));
                    }
                    let stem = mesh_id.rsplit('/').next().unwrap_or(&mesh_id);
                    let name = stem.trim_end_matches(".glb").to_owned();
                    if refreshed.kept_height {
                        kept.push(name.clone());
                    }
                    grown.push(name);
                }
                Err(why) => self
                    .output
                    .warning(format!("Couldn't bring a tree up to date: {why}")),
            }
        }
        if !grown.is_empty() {
            self.output.info(format!(
                "Grew this project's {} again as this editor's species, as nobody had \
                 changed them. A tree whose recipe was changed in the Tree Studio is kept.",
                grown.join(", ")
            ));
        }
        if !kept.is_empty() {
            self.output.info(format!(
                "Kept this project's {} at the height they were. Their species are now \
                 their real height: open one in the Tree Studio and press Reset, then Save, \
                 to grow it that tall.",
                kept.join(", ")
            ));
        }
    }

    /// Inserts a tree of `species`: Insert > Nature's species list.
    pub(super) fn insert_tree_species(&mut self, species: Preset, near: Option<InstanceId>) {
        if self
            .tree_studio
            .document
            .as_ref()
            .is_some_and(|document| species_named(&document.recipe.name) != Some(species))
        {
            self.open_tree_species(species);
        }
        self.tree_studio.species = Some(species);
        self.insert_tree(near);
    }

    /// Insert ▸ Nature ▸ a species ▸ Street size: `species` grown smaller,
    /// its crown lifted clear of a street ([`TreeRecipe::street_size`]), as
    /// its own recipe `assets/trees/<Species>Street.axtree`, so the
    /// full-size trees of that species keep their size.
    pub(super) fn insert_street_tree(&mut self, species: Preset, near: Option<InstanceId>) {
        let Some(recipe) = TreeRecipe::street_size(species) else {
            return self.insert_tree_species(species, near);
        };
        let stem = street_stem(species);
        if self
            .tree_studio
            .document
            .as_ref()
            .is_none_or(|document| document.name() != stem)
        {
            self.open_built_in_tree(species, &stem, recipe);
        }
        self.tree_studio.species = Some(species);
        self.insert_tree(near);
    }

    /// The Tree Studio tab: draws it, grows the open recipe again when it
    /// changed, and hands each grown model to `Assets`.
    pub(super) fn tree_studio_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
    ) {
        self.tree_studio_frame();
        self.tree_gallery_frame(render_state);
        let action = self.tree_studio.show(ui, render_state, &self.assets);
        if let Some(action) = action {
            self.tree_action(action);
        }
        // An edit made this frame starts growing at once.
        self.tree_studio_frame();
    }

    /// Takes in a grown tree and starts growing the recipe again if it was
    /// edited since.
    fn tree_studio_frame(&mut self) {
        if let Some(result) = self.tree_studio.take_grown() {
            self.take_grown_tree(result);
        }
        let Some(folder) = self.trees_folder() else {
            return;
        };
        if let Some(recipe) = self.tree_studio.needs_growing().cloned() {
            self.tree_studio
                .start_growing(recipe, move |recipe| grow(&folder, recipe));
        }
    }

    /// Lists the project's trees for the gallery and starts drawing the
    /// pictures its cards are missing, on a thread on the editor's GPU.
    pub(super) fn tree_gallery_frame(&mut self, render_state: Option<&RenderState>) {
        let project = self.project.as_ref().map(|project| project.folder.clone());
        let gallery = &mut self.tree_studio.gallery;
        gallery.scan(project.as_deref());
        let wanted = gallery.wanted();
        let Some(render_state) = render_state else {
            return;
        };
        if wanted.is_empty() {
            return;
        }
        let Some(cache) = axcenity_platform::cache_folder().map(|f| f.join(PICTURES_FOLDER)) else {
            return;
        };
        let (device, queue) = (render_state.device.clone(), render_state.queue.clone());
        let (send, receive) = std::sync::mpsc::channel();
        let subjects = wanted.clone();
        let started = std::thread::Builder::new()
            .name("tree pictures".to_owned())
            .spawn(move || {
                // Every card's kept picture first, at once (an older one
                // stays up until it's drawn again), then what's to draw.
                let mut to_draw = Vec::new();
                for subject in subjects {
                    match kept_tree_picture(&cache, project.as_deref(), &subject) {
                        Some((rgba, current)) => {
                            if !current {
                                to_draw.push(subject.clone());
                            }
                            let rgba = Ok(rgba);
                            if send.send(Picture { subject, rgba }).is_err() {
                                return;
                            }
                        }
                        None => to_draw.push(subject),
                    }
                }
                for subject in to_draw {
                    let rgba = tree_picture(&device, &queue, &cache, project.as_deref(), &subject);
                    if send.send(Picture { subject, rgba }).is_err() {
                        return;
                    }
                }
            });
        if let Ok(_thread) = started {
            gallery.drawing(&wanted, receive);
        }
    }

    fn trees_folder(&self) -> Option<PathBuf> {
        Some(self.project.as_ref()?.folder.join(TREES_FOLDER))
    }

    /// Shows a grown tree: in the preview, and in every tree of its kind in
    /// the scene, each resized as the model was (keeping its own scale).
    fn take_grown_tree(&mut self, result: Result<Grown, String>) {
        let grown = match result {
            Ok(grown) => grown,
            Err(why) => {
                self.tree_studio.error = Some(why);
                return;
            }
        };
        let Some(document) = &mut self.tree_studio.document else {
            return;
        };
        let mesh_id = document.mesh_id();
        // A model grown before, or written: asking for one that's neither
        // would only report a missing file (a recipe never grown, as a
        // species just opened is).
        let had_model = document.grown.is_some()
            || self
                .project
                .as_ref()
                .is_some_and(|project| project.folder.join(&mesh_id).is_file());
        document.grown = Some((grown.recipe.clone(), grown.glb));
        self.tree_studio.error = None;
        self.tree_studio.stats = Some(grown.stats);
        let new_size = (grown.model.size, grown.model.center);
        let old_size = match had_model.then(|| self.assets.model_slot(&mesh_id)) {
            Some(axcenity_assets::Slot::Ready(model)) => Some((model.size, model.center)),
            _ => None,
        };
        let model = self.assets.insert(&mesh_id, grown.model);
        self.tree_studio.viewer.show_model_again(&mesh_id, &model);
        if let Some(old_size) = old_size {
            self.resize_trees(&mesh_id, old_size, new_size);
        }
    }

    /// Resizes every MeshPart drawing `mesh_id` by how much its model's
    /// size changed from `old` to `new`, so each keeps its own scale.
    pub(super) fn resize_trees(
        &mut self,
        mesh_id: &str,
        (old, old_center): ([f32; 3], [f32; 3]),
        (new, new_center): ([f32; 3], [f32; 3]),
    ) {
        let same = |a: [f32; 3], b: [f32; 3]| {
            a.iter()
                .zip(&b)
                .all(|(a, b)| (a - b).abs() <= a.abs().max(1.0) * 1e-4)
        };
        if same(old, new) && same(old_center, new_center) {
            return;
        }
        let root = self.world.root();
        let edits: Vec<(InstanceId, Vec<Edit>)> = self
            .world
            .descendants(root)
            .into_iter()
            .filter_map(|id| {
                let instance = self.world.get(id)?;
                if instance.class() != ClassName::MeshPart
                    || instance.property("MeshId").and_then(Value::as_str) != Some(mesh_id)
                {
                    return None;
                }
                let Some(Value::Vector3(size)) = instance.property("Size") else {
                    return None;
                };
                let scale = |axis: usize, value: f32| {
                    if old[axis].abs() < 1e-6 {
                        value
                    } else {
                        value * new[axis] / old[axis]
                    }
                };
                let resized = Vector3::new(scale(0, size.x), scale(1, size.y), scale(2, size.z));
                let mut edits = vec![Edit::Property("Size", Value::Vector3(resized))];
                // A model is drawn with the middle of its box at the
                // part's Position, so where the box's middle moved in the
                // model (a crown grown wider one way), the part moves the
                // other, keeping the trunk's foot where it stood.
                if let Some(Value::Vector3(at)) = instance.property("Position") {
                    let turn = match instance.property("Orientation") {
                        Some(Value::Vector3(o)) => super::group_mesh::rotation_of(
                            axcenity_render::glam::Vec3::new(o.x, o.y, o.z),
                        ),
                        _ => axcenity_render::glam::Quat::IDENTITY,
                    };
                    let per_unit = |axis: usize, value: f32| {
                        if old[axis].abs() < 1e-6 {
                            0.0
                        } else {
                            (new_center[axis] - old_center[axis]) * value / old[axis]
                        }
                    };
                    let moved = turn
                        * axcenity_render::glam::Vec3::new(
                            per_unit(0, size.x),
                            per_unit(1, size.y),
                            per_unit(2, size.z),
                        );
                    if moved.length_squared() > 1e-8 {
                        let to = Vector3::new(at.x + moved.x, at.y + moved.y, at.z + moved.z);
                        edits.push(Edit::Property("Position", Value::Vector3(to)));
                    }
                }
                Some((id, edits))
            })
            .collect();
        if !edits.is_empty() && self.play.is_none() {
            self.change_many(Field::Property("Size"), "Grow trees".to_owned(), edits);
        }
    }

    /// Does what the Tree Studio asked.
    pub(super) fn tree_action(&mut self, action: TreeAction) {
        match action {
            TreeAction::OpenSpecies(species) => self.open_tree_species(species),
            TreeAction::OpenRecipe(path) => self.open_tree(&path),
            TreeAction::Save => {
                self.save_open_tree();
            }
            TreeAction::SaveAs(name) => self.save_tree_as(&name),
            TreeAction::Revert => self.revert_open_tree(),
            TreeAction::Insert => {
                let near = self.selected;
                self.insert_tree(near);
            }
        }
    }

    /// Opens the Tree Studio: on the selected tree's recipe when a grown
    /// tree is selected, or as it was.
    pub(super) fn open_tree_studio(&mut self) {
        let project = self.project.as_ref().map(|project| project.folder.clone());
        let selected = self.selected.and_then(|id| {
            let mesh_id = self.world.get(id)?.property("MeshId")?.as_str()?.to_owned();
            recipe_of(project.as_deref()?, &mesh_id)
        });
        match selected {
            Some(path) => self.open_tree(&path),
            None => self.layout.open(Pane::TreeStudio),
        }
    }

    /// Opens the recipe of `species` in the Tree Studio, writing the
    /// species' own into the project first if it hasn't one.
    pub(super) fn open_tree_species(&mut self, species: Preset) {
        self.open_built_in_tree(species, &species.file_stem(), TreeRecipe::preset(species));
    }

    /// Opens `species`' recipe `stem` (its own, or its street size's),
    /// writing `recipe` first if the project hasn't one.
    fn open_built_in_tree(&mut self, species: Preset, stem: &str, recipe: TreeRecipe) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("A tree's recipe is written into the project: save the project first.");
            return;
        };
        let path = format!("{TREES_FOLDER}/{stem}.axtree");
        if !project.join(&path).exists() {
            let folder = project.join(TREES_FOLDER);
            let written = std::fs::create_dir_all(&folder)
                .and_then(|()| std::fs::write(project.join(&path), recipe.to_json()));
            if let Err(err) = written {
                self.output
                    .error(format!("Could not write `{path}`: {err}"));
                return;
            }
            self.asset_browser.file_changed(&path);
        }
        self.tree_studio.species = Some(species);
        self.open_tree(&path);
    }

    /// Opens the recipe at `path` (`assets/trees/<Name>.axtree`) in the
    /// Tree Studio, keeping the open one's edits by writing them first.
    pub(super) fn open_tree(&mut self, path: &str) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        if self
            .tree_studio
            .document
            .as_ref()
            .is_some_and(|document| document.path == path)
        {
            self.layout.open(Pane::TreeStudio);
            return;
        }
        // The open recipe's edits are kept by saving them (Paul's choice,
        // 2026-12-14: no question each time); a toast says so, as nothing
        // else on screen does.
        let kept = self
            .tree_studio
            .unsaved()
            .then(|| self.tree_studio.document.as_ref().map(TreeDocument::name))
            .flatten();
        if self.tree_studio.unsaved() && !self.save_open_tree() {
            return;
        }
        if let Some(name) = kept {
            self.toasts
                .success(format!("Saved your changes to {name} before switching"));
        }
        let recipe = std::fs::read_to_string(project.join(path))
            .map_err(|e| e.to_string())
            .and_then(|text| TreeRecipe::from_json(&text));
        match recipe {
            Ok(mut recipe) => {
                // A tree kept at its old height when its species grew
                // ([`refresh_old_trees`]) opens at that height, so opening
                // it doesn't change the trees in the scene; Reset gives
                // its species' own.
                let model = project.join(path).with_extension("glb");
                if let Some(trunk) = grown_trunk(&model)
                    && (trunk - recipe.trunk.length).abs() > 1e-3
                {
                    recipe.set_height(trunk);
                }
                self.tree_studio
                    .open(TreeDocument::new(path.to_owned(), recipe));
                self.layout.open(Pane::TreeStudio);
            }
            Err(why) => self.output.error(format!("Could not open `{path}`: {why}")),
        }
    }

    /// Opens the recipe the tree model `mesh_id` was grown from.
    pub(super) fn open_tree_of_model(&mut self, mesh_id: &str) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        match recipe_of(&project, mesh_id) {
            Some(path) => self.open_tree(&path),
            None => self.output.warning(format!(
                "`{mesh_id}` has no recipe beside it (an .axtree of the same name)."
            )),
        }
    }

    /// Opens the recipe the MeshPart `id`'s model was grown from.
    pub(super) fn open_tree_of(&mut self, id: InstanceId) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let mesh_id = self
            .world
            .get(id)
            .and_then(|instance| instance.property("MeshId"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        match mesh_id.and_then(|mesh_id| recipe_of(&project, &mesh_id)) {
            Some(path) => self.open_tree(&path),
            None => self.output.warning(
                "That model wasn't grown from a tree recipe: insert a tree from Insert > \
                 Nature to shape one in the Tree Studio.",
            ),
        }
    }

    /// Writes the open recipe and its model. False (and says why) when it
    /// couldn't.
    pub(super) fn save_open_tree(&mut self) -> bool {
        let mut saved = Vec::new();
        let ok = self.save_trees(&mut saved);
        if ok && !saved.is_empty() {
            self.output.info(format!("Saved {}.", saved.join(", ")));
        }
        ok
    }

    /// Writes the open recipe and its model when it has changes (the
    /// project's Save). Adds what it wrote to `saved`. False when it
    /// couldn't.
    pub(super) fn save_trees(&mut self, saved: &mut Vec<String>) -> bool {
        let Some(folder) = self.trees_folder() else {
            return true;
        };
        if !self.tree_studio.unsaved() {
            return true;
        }
        // The model grown from the recipe as it is now: the one being
        // grown, or grown here and now.
        if self.tree_studio.growing()
            && let Some(result) = self.tree_studio.wait()
        {
            self.take_grown_tree(result);
        }
        let Some(document) = &self.tree_studio.document else {
            return true;
        };
        let recipe = document.recipe.clone();
        let glb = match &document.grown {
            Some((grown, glb)) if *grown == recipe => glb.clone(),
            _ => match grow(&folder, &recipe) {
                Ok(grown) => grown.glb,
                Err(why) => {
                    self.output
                        .error(format!("Could not grow `{}`: {why}", document.path));
                    return false;
                }
            },
        };
        let (path, mesh_id) = (document.path.clone(), document.mesh_id());
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return true;
        };
        let written = std::fs::write(project.join(&path), recipe.to_json())
            .and_then(|()| std::fs::write(project.join(&mesh_id), &glb));
        if let Err(err) = written {
            self.output
                .error(format!("Could not write `{path}`: {err}"));
            return false;
        }
        if let Some(document) = &mut self.tree_studio.document {
            document.mark_saved();
        }
        for file in [&path, &mesh_id] {
            self.asset_browser.file_changed(file);
        }
        saved.push(path);
        saved.push(mesh_id);
        true
    }

    /// Puts the open recipe back as it was last written, and its trees.
    fn revert_open_tree(&mut self) {
        let Some(path) = self.tree_studio.document.as_ref().map(|d| d.path.clone()) else {
            return;
        };
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let recipe = std::fs::read_to_string(project.join(&path))
            .map_err(|e| e.to_string())
            .and_then(|text| TreeRecipe::from_json(&text));
        match recipe {
            Ok(recipe) => {
                self.tree_studio.edit(|now| *now = recipe);
                if let Some(document) = &mut self.tree_studio.document {
                    document.mark_saved();
                }
            }
            Err(why) => self.output.error(format!("Could not read `{path}`: {why}")),
        }
    }

    /// Writes the open recipe as a new kind named `name`, opens it, and
    /// changes the selected trees of the old kind to it (one undo step).
    fn save_tree_as(&mut self, name: &str) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let Some(old) = self.tree_studio.document.as_ref() else {
            return;
        };
        let stem = name.replace(' ', "");
        let path = format!("{TREES_FOLDER}/{stem}.axtree");
        if path == old.path || project.join(&path).exists() {
            self.output
                .error(format!("There's already a tree named `{stem}`."));
            return;
        }
        let old_mesh = old.mesh_id();
        let old_grown = old.grown.is_some();
        let old_written = project.join(&old_mesh).is_file();
        let mut recipe = old.recipe.clone();
        // Keeps its species' name, so Reset still knows what it started as.
        if species_named(&recipe.name).is_none() {
            recipe.name = name.to_owned();
        }
        if let Err(err) = std::fs::write(project.join(&path), recipe.to_json()) {
            self.output
                .error(format!("Could not write `{path}`: {err}"));
            return;
        }
        // The edited model the old kind's trees are drawn with now.
        let edited = match (old_grown || old_written).then(|| self.assets.model_slot(&old_mesh)) {
            Some(axcenity_assets::Slot::Ready(model)) => Some((model.size, model.center)),
            _ => None,
        };
        let mut document = TreeDocument::new(path.clone(), recipe);
        // Unsaved, so Save writes its model.
        document.mark_unsaved();
        self.tree_studio.open(document);
        if !self.save_open_tree() {
            return;
        }
        // The selected trees of the old kind are the new kind now (they're
        // already its size).
        let new_mesh = model_of(&path);
        let edits: Vec<(InstanceId, Vec<Edit>)> = self
            .selection
            .iter()
            .copied()
            .filter(|id| {
                self.world
                    .get(*id)
                    .and_then(|instance| instance.property("MeshId"))
                    .and_then(Value::as_str)
                    == Some(old_mesh.as_str())
            })
            .map(|id| {
                (
                    id,
                    vec![Edit::Property("MeshId", Value::String(new_mesh.clone()))],
                )
            })
            .collect();
        if !edits.is_empty() {
            self.change_many(Field::Property("MeshId"), format!("Use tree {stem}"), edits);
            self.history.seal();
        }
        // The other trees of the old kind go back to what it last saved. A
        // kind whose model was never written keeps the edited one, rather
        // than its trees turning to boxes and an error for a missing file.
        if old_written {
            self.assets.forget(&old_mesh);
            if let (Some(edited), Some(saved)) = (edited, self.assets.model_blocking(&old_mesh)) {
                self.resize_trees(&old_mesh, edited, (saved.size, saved.center));
                self.history.seal();
            }
        }
        self.output.info(format!(
            "Saved the new kind of tree `{path}`. Insert or select trees to use it."
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::copy_of_example;

    /// Grows the open recipe as the tab would, waiting for it.
    fn grow_now(app: &mut EditorApp) {
        app.tree_studio_frame();
        let result = app.tree_studio.wait().expect("a tree is growing");
        app.take_grown_tree(result);
    }

    fn trees_of(app: &EditorApp, mesh_id: &str) -> Vec<InstanceId> {
        let root = app.world.root();
        app.world
            .descendants(root)
            .into_iter()
            .filter(|id| {
                app.world
                    .get(*id)
                    .and_then(|i| i.property("MeshId"))
                    .and_then(Value::as_str)
                    == Some(mesh_id)
            })
            .collect()
    }

    fn size_of(app: &EditorApp, id: InstanceId) -> Vector3 {
        match app.world.get(id).unwrap().property("Size") {
            Some(Value::Vector3(size)) => *size,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn grow_trees_grows_species_and_edited_recipes_without_a_window() {
        let folder = copy_of_example("touched", "grow-trees");
        // A species writes its recipe and model the first time.
        let line: serde_json::Value =
            serde_json::from_str(&grow_one(&folder, "Dead Tree").unwrap()).unwrap();
        assert_eq!(line["name"], "DeadTree");
        assert_eq!(line["mesh"], "assets/trees/DeadTree.glb");
        assert_eq!(line["grown"], true);
        assert_eq!(line["stand_in"], true);
        let triangles = line["triangles"].as_array().unwrap();
        assert!(triangles.len() >= 4, "{triangles:?}");
        assert!(folder.join("assets/trees/DeadTree.glb").exists());
        // Asked again, its model is up to date.
        let again: serde_json::Value =
            serde_json::from_str(&grow_one(&folder, "DeadTree").unwrap()).unwrap();
        assert_eq!(again["grown"], false);
        // A copy of its recipe with another seed, as a build script would
        // write, grows a tree of its own.
        let trees = folder.join(TREES_FOLDER);
        let mut recipe =
            TreeRecipe::from_json(&std::fs::read_to_string(trees.join("DeadTree.axtree")).unwrap())
                .unwrap();
        recipe.seed += 1;
        std::fs::write(trees.join("SnagB.axtree"), recipe.to_json()).unwrap();
        let other: serde_json::Value =
            serde_json::from_str(&grow_one(&folder, "SnagB").unwrap()).unwrap();
        assert_eq!(other["mesh"], "assets/trees/SnagB.glb");
        assert_eq!(other["grown"], true);
        assert_ne!(
            std::fs::read(trees.join("SnagB.glb")).unwrap(),
            std::fs::read(trees.join("DeadTree.glb")).unwrap()
        );
        // A species with its own seed and height, named as asked, then
        // with coarser bark and a smaller budget.
        let grow = |spec: &str| -> serde_json::Value {
            serde_json::from_str(&grow_one(&folder, spec).unwrap()).unwrap()
        };
        let tall = grow("SnagTall=Dead Tree,seed=7,height=40");
        assert_eq!(tall["mesh"], "assets/trees/SnagTall.glb");
        assert_eq!(tall["grown"], true);
        let (height, first) = (
            tall["size"][1].as_f64().unwrap(),
            line["size"][1].as_f64().unwrap(),
        );
        assert!(
            height > first * 1.3,
            "made taller: {height} against {first}"
        );
        let lean = grow("SnagLean=Dead Tree,seed=7,height=40,detail=0.5,bark=0.5");
        let triangles = |tree: &serde_json::Value| tree["triangles"][0].as_u64().unwrap();
        assert!(
            triangles(&lean) < triangles(&tall),
            "fewer triangles: {} against {}",
            triangles(&lean),
            triangles(&tall)
        );
        // Thinner: the trunk's radius goes with girth.
        let thin = grow("SnagThin=Dead Tree,seed=7,height=40,girth=0.5");
        let radius = |tree: &serde_json::Value| tree["trunk_radius"].as_f64().unwrap();
        assert!((radius(&thin) / radius(&tall) - 0.5).abs() < 1e-3);
        // A narrower crown.
        let narrow = grow("OakNarrow=Oak,seed=7,spread=0.6");
        let wide = grow("OakWide=Oak,seed=7");
        let width = |tree: &serde_json::Value| tree["size"][0].as_f64().unwrap();
        assert!(
            width(&narrow) < width(&wide) * 0.85,
            "{} against {}",
            width(&narrow),
            width(&wide)
        );
        // The same again changes nothing.
        assert_eq!(grow("SnagTall=Dead Tree,seed=7,height=40")["grown"], false);
        // Names that are neither, and settings it doesn't know, are refused.
        assert!(grow_one(&folder, "Nothing").is_err());
        assert!(grow_one(&folder, "X=Oak,size=3").is_err());
        assert!(grow_one(&folder, "../X=Oak").is_err());
    }

    #[test]
    fn a_maples_street_size_is_a_recipe_of_its_own_beside_the_full_size_one() {
        // Insert ▸ Nature ▸ Maple ▸ Full size or Street size (the street
        // review, 2026-12-30): both are Maples, the street size its own
        // recipe, so making one doesn't change the other's trees.
        let folder = copy_of_example("touched", "tree-street-size");
        let mut app = EditorApp::new(Some(&folder));
        app.insert_tree_species(Preset::Maple, None);
        app.insert_street_tree(Preset::Maple, None);
        let full = trees_of(&app, "assets/trees/Maple.glb");
        let street = trees_of(&app, "assets/trees/MapleStreet.glb");
        assert_eq!((full.len(), street.len()), (1, 1));
        let (tall, small) = (size_of(&app, full[0]).y, size_of(&app, street[0]).y);
        assert!(small < tall * 0.6, "{small} against {tall}");
        assert!(folder.join("assets/trees/MapleStreet.axtree").exists());
        // It opens as a Maple, and Reset keeps it at its street size.
        let document = app.tree_studio.document.as_ref().unwrap();
        assert_eq!(document.path, "assets/trees/MapleStreet.axtree");
        assert_eq!(document.species(), Preset::Maple);
        assert_eq!(
            document.species_recipe(),
            TreeRecipe::street_size(Preset::Maple).unwrap()
        );
        // So does growing it without a window, by its name.
        let line: serde_json::Value =
            serde_json::from_str(&grow_one(&folder, "MapleStreet").unwrap()).unwrap();
        assert_eq!(line["name"], "MapleStreet");
        // A species without a street size inserts its full size.
        app.insert_street_tree(Preset::Poplar, None);
        assert_eq!(trees_of(&app, "assets/trees/Poplar.glb").len(), 1);
    }

    #[test]
    fn the_tree_studio_shapes_a_species_live_in_the_scene_and_saves_it() {
        let folder = copy_of_example("touched", "tree-studio");
        let mut app = EditorApp::new(Some(&folder));
        // Insert > Nature > Maple writes the maple's files and opens nothing.
        app.insert_tree_species(Preset::Maple, None);
        let mesh_id = "assets/trees/Maple.glb";
        let maple = trees_of(&app, mesh_id);
        assert_eq!(maple.len(), 1);
        let before = size_of(&app, maple[0]);
        assert!(folder.join("assets/trees/Maple.axtree").exists());

        // Edit in Tree Studio opens its recipe.
        app.apply(maple[0], Edit::OpenInTreeStudio);
        assert!(app.layout.is_open(Pane::TreeStudio));
        let document = app.tree_studio.document.as_ref().unwrap();
        assert_eq!(document.path, "assets/trees/Maple.axtree");
        assert_eq!(document.species(), Preset::Maple);
        grow_now(&mut app);
        assert!(
            app.tree_studio.stats.is_some(),
            "{:?}",
            app.tree_studio.error
        );
        assert_eq!(
            size_of(&app, maple[0]),
            before,
            "the same recipe grows the same tree"
        );

        // Twice as tall, with red leaves: the scene's maple grows with it.
        app.tree_studio.edit(|recipe| {
            recipe.set_height(recipe.height() * 2.0);
            crate::tree_studio::paint_leaves(&mut recipe.leaves, [0.42, 0.03, 0.02]);
        });
        assert!(app.unsaved(), "the recipe waits for Save");
        grow_now(&mut app);
        let after = size_of(&app, maple[0]);
        assert!(
            after.y > before.y * 1.8 && after.y < before.y * 2.2,
            "{before:?} -> {after:?}"
        );
        let model = app.assets.model_blocking(mesh_id).unwrap();
        let leaves = model
            .primitives
            .iter()
            .find(|p| p.material.name == "Leaves")
            .unwrap();
        assert!((leaves.material.base_color[0] - 0.42).abs() < 1e-3);
        assert!(leaves.material.base_color_texture.is_some());
        assert!(
            folder
                .join("assets/trees/textures/leaves_maple_sprays_paint.png")
                .exists()
        );

        // Save writes the recipe and its model; a fresh load reads them.
        assert!(app.save());
        assert!(!app.tree_studio.unsaved());
        let text = std::fs::read_to_string(folder.join("assets/trees/Maple.axtree")).unwrap();
        let saved = TreeRecipe::from_json(&text).unwrap();
        assert_eq!(saved.leaves.color, [0.42, 0.03, 0.02]);
        let bytes = std::fs::read(folder.join(mesh_id)).unwrap();
        let reloaded = axcenity_assets::load_model(
            &bytes,
            &folder.join(TREES_FOLDER),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        assert!((reloaded.size[1] - model.size[1]).abs() < 1e-3);

        // Undo over the tab puts the recipe back; the tree follows.
        assert!(app.tree_studio.undo());
        grow_now(&mut app);
        let back = size_of(&app, maple[0]);
        assert!(
            (back.y - before.y).abs() < before.y * 0.02,
            "{before:?} {back:?}"
        );
    }

    #[test]
    fn save_as_new_makes_another_kind_for_the_selected_trees_only() {
        let folder = copy_of_example("touched", "tree-save-as");
        let mut app = EditorApp::new(Some(&folder));
        app.insert_tree_species(Preset::Oak, None);
        app.insert_tree_species(Preset::Oak, None);
        let oaks = trees_of(&app, "assets/trees/Oak.glb");
        assert_eq!(oaks.len(), 2);
        let other_size = size_of(&app, oaks[1]);
        app.open_tree_of(oaks[0]);
        grow_now(&mut app);
        app.tree_studio
            .edit(|recipe| recipe.set_height(recipe.height() * 0.5));
        grow_now(&mut app);
        app.selection = vec![oaks[0]];
        app.tree_action(TreeAction::SaveAs("Short Oak".to_owned()));
        assert_eq!(
            app.tree_studio.document.as_ref().unwrap().path,
            "assets/trees/ShortOak.axtree"
        );
        assert!(folder.join("assets/trees/ShortOak.glb").exists());
        assert_eq!(trees_of(&app, "assets/trees/ShortOak.glb"), vec![oaks[0]]);
        // The other oak is an oak as it was saved.
        assert_eq!(trees_of(&app, "assets/trees/Oak.glb"), vec![oaks[1]]);
        let other = size_of(&app, oaks[1]);
        assert!((other.y - other_size.y).abs() < other_size.y * 0.02);
        assert!(size_of(&app, oaks[0]).y < other.y * 0.6);
        let oak = TreeRecipe::from_json(
            &std::fs::read_to_string(folder.join("assets/trees/Oak.axtree")).unwrap(),
        )
        .unwrap();
        assert_eq!(oak, TreeRecipe::preset(Preset::Oak));
    }

    #[test]
    fn save_as_new_from_a_kind_never_grown_into_a_file_says_nothing_is_missing() {
        // The showcase shoot's project had a Maple recipe but no Maple.glb.
        let folder = copy_of_example("touched", "tree-save-as-unwritten");
        let mut app = EditorApp::new(Some(&folder));
        app.open_tree_species(Preset::Maple);
        grow_now(&mut app);
        let _ = std::fs::remove_file(folder.join("assets/trees/Maple.glb"));
        app.tree_studio
            .edit(|recipe| recipe.set_height(recipe.height() * 2.0));
        grow_now(&mut app);
        app.tree_action(TreeAction::SaveAs("Maple 2".to_owned()));
        assert!(folder.join("assets/trees/Maple2.glb").exists());
        let errors = app.assets.take_errors();
        assert!(
            !errors.iter().any(|error| error.contains("Maple.glb")),
            "{errors:?}"
        );
        let said: Vec<&str> = app.output.lines().iter().map(|l| l.text.as_str()).collect();
        assert!(
            said.iter().any(|line| line.contains("Saved the new kind")),
            "{said:?}"
        );
    }

    #[test]
    fn switching_species_saves_the_open_recipes_edits_and_says_so() {
        let folder = copy_of_example("touched", "tree-studio-switch");
        let mut app = EditorApp::new(Some(&folder));
        app.open_tree_species(Preset::Oak);
        // Nothing changed: nothing saved, nothing said.
        app.open_tree_species(Preset::Willow);
        assert!(app.toasts.texts().is_empty(), "{:?}", app.toasts.texts());
        app.tree_studio.edit(|recipe| recipe.trunk.lean = 12.0);
        app.open_tree_species(Preset::Oak);
        assert!(
            app.toasts
                .texts()
                .contains(&"Saved your changes to Willow before switching"),
            "{:?}",
            app.toasts.texts()
        );
        let willow = TreeRecipe::from_json(
            &std::fs::read_to_string(folder.join("assets/trees/Willow.axtree")).unwrap(),
        )
        .unwrap();
        assert_eq!(willow.trunk.lean, 12.0);
    }

    #[test]
    fn the_tree_studio_tab_draws_every_section() {
        let folder = copy_of_example("touched", "tree-studio-draw");
        let mut app = EditorApp::new(Some(&folder));
        app.open_tree_species(Preset::Willow);
        let ctx = crate::theme::test_context();
        for _ in 0..2 {
            let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| app.tree_studio_pane(ui, None));
            });
        }
        let result = app.tree_studio.wait();
        if let Some(result) = result {
            app.take_grown_tree(result);
        }
        assert!(
            app.tree_studio.stats.is_some(),
            "{:?}",
            app.tree_studio.error
        );
        // A picture of the tab to look at: set `AXCENITY_SNAPSHOTS` to a
        // folder.
        if let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) {
            crate::snapshot::snapshot_rendered(
                &out.join("tree-studio.png"),
                egui::vec2(1440.0, 900.0),
                vec![Vec::new(); 6],
                |ui, render_state| {
                    egui::CentralPanel::default()
                        .show(ui, |ui| app.tree_studio_pane(ui, Some(render_state)));
                },
            );
        }
    }

    /// Draws every species side by side into `AXCENITY_SNAPSHOTS` (a
    /// folder): `cargo test -p axcenity-editor tree_species_picture --
    /// --ignored`.
    /// The renderer for the tree pictures below: as the editor's
    /// thumbnails draw, or at `AXCENITY_QUALITY` (`Low`, `Medium`, `High`
    /// or `Ultra`), for a machine short of memory.
    fn picture_renderer(
        device: &axcenity_render::wgpu::Device,
        queue: &axcenity_render::wgpu::Queue,
        width: u32,
        height: u32,
    ) -> axcenity_render::TextureRenderer {
        use axcenity_render::{GraphicsSettings, Quality};
        let quality = match std::env::var("AXCENITY_QUALITY").as_deref() {
            Ok("Low") => Quality::Low,
            Ok("Medium") => Quality::Medium,
            Ok("Ultra") => Quality::Ultra,
            Ok("High") => Quality::High,
            _ => return axcenity_render::TextureRenderer::new(device, queue, width, height),
        };
        // MSAA unless `AXCENITY_AA` says otherwise (FXAA takes far less
        // memory on a software renderer).
        use axcenity_render::AntiAliasing;
        let anti_aliasing = match std::env::var("AXCENITY_AA").as_deref() {
            Ok("Off") => AntiAliasing::Off,
            Ok("Fxaa") => AntiAliasing::Fxaa,
            Ok("Msaa2") => AntiAliasing::Msaa2,
            _ => AntiAliasing::Msaa4,
        };
        let settings = GraphicsSettings {
            anti_aliasing: Some(anti_aliasing),
            ..GraphicsSettings::preset(quality)
        };
        axcenity_render::TextureRenderer::with_graphics(device, queue, (width, height), settings)
    }

    #[test]
    #[ignore]
    fn tree_species_picture() {
        use axcenity_render::glam::Vec3;
        let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
            return;
        };
        let instance = axcenity_render::adapters::instance();
        let Some((device, queue)) =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
                .ok()
                .and_then(|adapter| {
                    pollster::block_on(adapter.request_device(&Default::default())).ok()
                })
        else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let project = crate::character_studio::test_folder("tree-species-picture");
        let mut world = World::new();
        let workspace = world.workspace();
        let (mut x, mut tallest) = (0.0f32, 0.0f32);
        let only: Option<String> = std::env::var("AXCENITY_TREES").ok();
        for preset in Preset::ALL {
            if only
                .as_ref()
                .is_some_and(|only| !only.split(',').any(|name| name == preset.file_stem()))
            {
                continue;
            }
            // `AXCENITY_TREE_LEAVES=0` draws them bare (their winter
            // look) and `AXCENITY_TREE_SEED` another tree of each.
            let bare = std::env::var("AXCENITY_TREE_LEAVES").is_ok_and(|v| v == "0");
            let seed: Option<u64> = std::env::var("AXCENITY_TREE_SEED")
                .ok()
                .and_then(|v| v.parse().ok());
            let files = tree_files_named(&project, &preset.file_stem(), || {
                let mut recipe = TreeRecipe::preset(preset);
                recipe.leaves.enabled &= !bare;
                recipe.seed = seed.unwrap_or(recipe.seed);
                recipe
            })
            .unwrap();
            let part = world.create(ClassName::MeshPart).unwrap();
            let size = files.size;
            tallest = tallest.max(size.y);
            x += size.x.max(size.z) / 2.0 + 4.0;
            for (name, value) in [
                ("Anchored", Value::Bool(true)),
                ("MeshId", Value::String(files.mesh_id.clone())),
                ("Size", Value::Vector3(size)),
                (
                    "Position",
                    Value::Vector3(Vector3::new(x, size.y / 2.0, 0.0)),
                ),
            ] {
                world.set_property(part, name, value).unwrap();
            }
            world.set_parent(part, Some(workspace)).unwrap();
            x += size.x.max(size.z) / 2.0 + 4.0;
        }
        let assets = axcenity_assets::Assets::new(&project);
        // Far enough back for the whole row, and for the tallest of a
        // short row.
        let tall = tallest * 0.55 / 22.5f32.to_radians().tan();
        // Aimed at half the tallest's height, never above 14 units (a
        // shrub alone was below the frame).
        let middle = Vec3::new(x / 2.0, (tallest * 0.5).min(14.0), 0.0);
        let camera = axcenity_render::Camera {
            position: middle + Vec3::new(0.0, (tallest * 0.3).min(4.0), (x * 0.5).max(tall)),
            look_at: middle,
            fov_y_degrees: 45.0,
        };
        let (width, height) = (2400, 900);
        let mut renderer = picture_renderer(&device, &queue, width, height);
        // Models load the first time they're drawn.
        for _ in 0..8 {
            let list = axcenity_scene::build_draw_list(&world, &assets, camera);
            renderer.render(&list).unwrap();
        }
        let pixels = renderer.read_pixels();
        std::fs::create_dir_all(&out).unwrap();
        crate::snapshot::save_png(&out.join("tree-species.png"), (width, height), &pixels);
    }

    /// Draws an oak's trunk and lower crown up close, and the gallery's
    /// picture of each species, into `AXCENITY_SNAPSHOTS` (a folder):
    /// `cargo test -p axcenity-editor tree_close_up_picture -- --ignored`.
    #[test]
    #[ignore]
    fn tree_close_up_picture() {
        use axcenity_render::glam::Vec3;
        let Some(out) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
            return;
        };
        let instance = axcenity_render::adapters::instance();
        let Some((device, queue)) =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
                .ok()
                .and_then(|adapter| {
                    pollster::block_on(adapter.request_device(&Default::default())).ok()
                })
        else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        std::fs::create_dir_all(&out).unwrap();
        let project = crate::character_studio::test_folder("tree-close-up-picture");
        let species: Vec<Preset> = match std::env::var("AXCENITY_TREES") {
            Ok(only) => Preset::ALL
                .into_iter()
                .filter(|preset| only.split(',').any(|name| name == preset.file_stem()))
                .collect(),
            Err(_) => Preset::ALL.to_vec(),
        };
        // The gallery's pictures, side by side (drawn as the editor draws
        // them, so not on a machine that asked for a lighter renderer).
        let cache = project.join("cache");
        let (w, h) = PICTURE_SIZE;
        let mut sheet = vec![0u8; (w * h * 4) as usize * species.len()];
        let row = (w * 4) as usize * species.len();
        let gallery = std::env::var_os("AXCENITY_QUALITY").is_none();
        for (i, preset) in species.iter().enumerate().filter(|_| gallery) {
            let rgba =
                tree_picture(&device, &queue, &cache, None, &Subject::Species(*preset)).unwrap();
            for y in 0..h as usize {
                let from = y * (w * 4) as usize;
                let to = y * row + i * (w * 4) as usize;
                sheet[to..to + (w * 4) as usize]
                    .copy_from_slice(&rgba[from..from + (w * 4) as usize]);
            }
        }
        if gallery {
            crate::snapshot::save_png(
                &out.join("tree-gallery-pictures.png"),
                (w * species.len() as u32, h),
                &sheet,
            );
        }
        // Up close: the trunk and the leaves overhead.
        // (`AXCENITY_TREE_LEAVES=0` for its bare limbs, and
        // `AXCENITY_TREE_VIEW=x,y,z,x,y,z` for another eye and target.)
        let preset = species.first().copied().unwrap_or(Preset::Oak);
        let bare = std::env::var("AXCENITY_TREE_LEAVES").is_ok_and(|v| v == "0");
        let _ = std::fs::remove_file(
            project
                .join(TREES_FOLDER)
                .join(format!("{}.axtree", preset.file_stem())),
        );
        let files = tree_files_named(&project, &preset.file_stem(), || {
            let mut recipe = TreeRecipe::preset(preset);
            recipe.leaves.enabled &= !bare;
            recipe
        })
        .unwrap();
        let view: Vec<f32> = std::env::var("AXCENITY_TREE_VIEW")
            .ok()
            .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
            .filter(|v: &Vec<f32>| v.len() == 6)
            .unwrap_or_else(|| vec![1.5, 3.0, 7.0, 0.0, 6.5, 0.0]);
        let mut world = World::new();
        let workspace = world.workspace();
        let part = world.create(ClassName::MeshPart).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(files.mesh_id.clone())),
            ("Size", Value::Vector3(files.size)),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, files.size.y / 2.0, 0.0)),
            ),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        world.set_parent(part, Some(workspace)).unwrap();
        let assets = axcenity_assets::Assets::new(&project);
        let camera = axcenity_render::Camera {
            position: Vec3::new(view[0], view[1], view[2]),
            look_at: Vec3::new(view[3], view[4], view[5]),
            fov_y_degrees: 60.0,
        };
        let (width, height) = (1600, 900);
        let mut renderer = picture_renderer(&device, &queue, width, height);
        for _ in 0..8 {
            let list = axcenity_scene::build_draw_list(&world, &assets, camera);
            renderer.render(&list).unwrap();
        }
        crate::snapshot::save_png(
            &out.join("tree-close-up.png"),
            (width, height),
            &renderer.read_pixels(),
        );
    }

    #[test]
    fn a_tree_writes_its_recipe_and_model_once_and_loads_as_a_model() {
        let project = crate::character_studio::test_folder("insert-tree");
        let first = tree_files(&project, Preset::Oak).unwrap();
        assert!(first.grown);
        assert_eq!(first.mesh_id, "assets/trees/Oak.glb");
        // At its real height, about 22 m (62 units of trunk), since
        // 2026-12-29.
        assert!(
            first.size.y > 55.0 && first.size.y < 80.0,
            "{:?}",
            first.size
        );
        let again = tree_files(&project, Preset::Oak).unwrap();
        assert!(!again.grown);
        assert_eq!(again.size, first.size);

        // The model loads with its bark, base and leaves, each with its
        // file's two simpler copies, and sways as a tree.
        let bytes = std::fs::read(project.join(&first.mesh_id)).unwrap();
        let folder = project.join(TREES_FOLDER);
        let model =
            axcenity_assets::load_model(&bytes, &folder, axcenity_assets::ModelFormat::Gltf)
                .unwrap();
        let names: Vec<&str> = model
            .primitives
            .iter()
            .map(|p| p.material.name.as_str())
            .collect();
        assert_eq!(names, ["TrunkBase", "Bark", "Leaves"]);
        for primitive in &model.primitives {
            let material = &primitive.material;
            // The leaves, cut out, also get the loader's far card copy.
            let copies = if material.name == "Leaves" { 3 } else { 2 };
            assert_eq!(primitive.lods.len(), copies, "{}", material.name);
            assert!(material.sway > 0.0);
            // Its bark and leaves are textured, from maps written beside it.
            assert!(material.base_color_texture.is_some(), "{}", material.name);
            assert!(material.normal_texture.is_some(), "{}", material.name);
        }
        assert!(folder.join(textures::OAK_BARK).exists());
        assert!(!folder.join(textures::PINE_NEEDLES).exists());
        let leaves = &model.primitives[2].material;
        assert!(matches!(
            leaves.alpha_mode,
            axcenity_assets::AlphaMode::Mask { .. }
        ));
        assert!((model.size[1] - first.size.y).abs() < 1e-3);

        // A recipe edited by hand is kept, and grows its model again.
        let recipe = project.join("assets/trees/Oak.axtree");
        let mut edited = TreeRecipe::from_json(&std::fs::read_to_string(&recipe).unwrap()).unwrap();
        edited.trunk.length = 14.0;
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&recipe, edited.to_json()).unwrap();
        let regrown = tree_files(&project, Preset::Oak).unwrap();
        assert!(regrown.grown);
        assert!(regrown.size.y < first.size.y);
    }

    #[test]
    fn every_built_in_tree_map_is_listed_as_shipped() {
        // So the next editor knows it as one of ours: after re-baking a
        // picture, run scripts/tree-texture-history.py.
        for (name, bytes) in TEXTURES {
            assert!(
                listed(SHIPPED, name, bytes),
                "{name}: run scripts/tree-texture-history.py"
            );
        }
    }

    #[test]
    fn an_older_built_in_map_is_replaced_and_ones_own_is_kept() {
        let old = b"an older editor's birch bark".as_slice();
        let list = format!("bark_birch_color.jpg {:016x}\n", fnv1a(old));
        assert!(listed(&list, "textures/bark_birch_color.jpg", old));
        assert!(!listed(
            &list,
            "textures/bark_birch_color.jpg",
            b"painted by hand"
        ));
        assert!(!listed(&list, "textures/bark_oak_color.jpg", old));

        let project = crate::character_studio::test_folder("tree-maps-refresh");
        tree_files(&project, Preset::Birch).unwrap();
        let folder = project.join(TREES_FOLDER);
        let file = folder.join(textures::BIRCH_BARK);
        let (_, current) = TEXTURES
            .iter()
            .find(|(name, _)| *name == textures::BIRCH_BARK)
            .unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), *current);
        let recipe = TreeRecipe::preset(Preset::Birch);
        // One an older editor wrote, that nobody changed, is brought up
        // to date.
        std::fs::write(&file, old).unwrap();
        texture_maps_shipped(&folder, &recipe, &list).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), *current);
        // One someone painted is kept.
        std::fs::write(&file, b"painted by hand").unwrap();
        texture_maps_shipped(&folder, &recipe, &list).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"painted by hand");
    }

    #[test]
    fn every_built_in_tree_recipe_is_listed_as_shipped() {
        // So the next editor knows a project's copy as one of ours, not
        // someone's own.
        let missing: Vec<String> = built_in_recipes()
            .into_iter()
            .filter(|(stem, recipe)| !listed(SHIPPED_RECIPES, stem, recipe.to_json().as_bytes()))
            .map(|(stem, recipe)| format!("{stem} {:016x}", fnv1a(recipe.to_json().as_bytes())))
            .collect();
        assert!(
            missing.is_empty(),
            "add these lines to assets/trees/shipped-recipes.txt:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn an_old_built_in_tree_grows_again_and_ones_own_is_kept() {
        let project = crate::character_studio::test_folder("tree-recipes-refresh");
        let folder = project.join(TREES_FOLDER);
        // Today's Boxwood, grown by today's generator.
        tree_files(&project, Preset::Boxwood).unwrap();
        let boxwood = folder.join("Boxwood.glb");
        assert_eq!(grown_by(&boxwood), Some(tree::TREE_GENERATOR_VERSION));
        let boxwood_written = std::fs::metadata(&boxwood).unwrap().modified().unwrap();
        // A Juniper an older editor wrote, recipe and model.
        let old = b"{ \"name\": \"an older editor's Juniper\" }".as_slice();
        std::fs::write(folder.join("Juniper.axtree"), old).unwrap();
        std::fs::write(folder.join("Juniper.glb"), b"an older model").unwrap();
        // Today's Bush recipe, its model from an older generator.
        tree_files(&project, Preset::Bush).unwrap();
        std::fs::write(folder.join("Bush.glb"), b"an older model").unwrap();
        // Someone's own Bramble.
        let mut own = TreeRecipe::preset(Preset::Bramble);
        own.trunk.length *= 1.5;
        std::fs::write(folder.join("Bramble.axtree"), own.to_json()).unwrap();
        std::fs::write(folder.join("Bramble.glb"), b"their model").unwrap();

        let list = format!("Juniper {:016x}\n", fnv1a(old));
        let grown = refresh_old_trees_listed(&project, &list);
        let mut models: Vec<String> = grown.into_iter().map(|r| r.unwrap().mesh_id).collect();
        models.sort();
        assert_eq!(
            models,
            ["assets/trees/Bush.glb", "assets/trees/Juniper.glb"]
        );
        let today = TreeRecipe::preset(Preset::Juniper).to_json();
        assert_eq!(
            std::fs::read_to_string(folder.join("Juniper.axtree")).unwrap(),
            today
        );
        for stem in ["Juniper", "Bush"] {
            let model = folder.join(format!("{stem}.glb"));
            assert_eq!(grown_by(&model), Some(tree::TREE_GENERATOR_VERSION));
        }
        // Their Bramble is kept, and today's Boxwood isn't grown again.
        assert_eq!(
            std::fs::read(folder.join("Bramble.glb")).unwrap(),
            b"their model"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("Bramble.axtree")).unwrap(),
            own.to_json()
        );
        assert_eq!(
            std::fs::metadata(&boxwood).unwrap().modified().unwrap(),
            boxwood_written
        );
        // Once done, nothing's left to do.
        assert!(refresh_old_trees_listed(&project, &list).is_empty());
    }

    #[test]
    fn a_tree_brought_up_to_date_keeps_the_height_it_had() {
        // The Maple grew to its real height (2026-12-29); a project's
        // Maple from before is 22 units tall, and so are its trees.
        let project = crate::character_studio::test_folder("tree-recipes-kept-height");
        let folder = project.join(TREES_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        let today = TreeRecipe::preset(Preset::Maple);
        assert!(today.trunk.length > 50.0);
        let mut old = today.clone();
        old.set_height(22.0);
        let old = old.to_json();
        std::fs::write(folder.join("Maple.axtree"), &old).unwrap();
        std::fs::write(folder.join("Maple.glb"), b"an older model").unwrap();
        let list = format!("Maple {:016x}\n", fnv1a(old.as_bytes()));

        let grown = refresh_old_trees_listed(&project, &list);
        let [Ok(refreshed)] = grown.as_slice() else {
            panic!("{grown:?}");
        };
        assert!(refreshed.kept_height);
        // Its recipe is today's, its model grown at the old height.
        assert_eq!(
            std::fs::read_to_string(folder.join("Maple.axtree")).unwrap(),
            today.to_json()
        );
        let model = folder.join("Maple.glb");
        assert_eq!(grown_trunk(&model), Some(22.0));
        assert_eq!(grown_by(&model), Some(tree::TREE_GENERATOR_VERSION));
        assert!(refreshed.size[1] < 30.0, "{:?}", refreshed.size);
        // Once done, nothing's left to do, and the next generator keeps
        // the height too.
        assert!(refresh_old_trees_listed(&project, &list).is_empty());
    }

    #[test]
    fn the_gallery_shows_a_kept_picture_at_once_until_its_drawn_again() {
        let cache = crate::character_studio::test_folder("tree-pictures-kept");
        let subject = Subject::Species(Preset::Birch);
        // Before any is drawn here, the one that came with the editor.
        let shipped = shipped_picture(Preset::Birch);
        assert!(shipped.is_some());
        assert_eq!(kept_tree_picture(&cache, None, &subject), shipped);
        let (width, height) = PICTURE_SIZE;
        let save = |file: &Path, shade: u8| {
            let rgba = vec![shade; (width * height * 4) as usize];
            image::save_buffer(file, &rgba, width, height, image::ColorType::Rgba8).unwrap();
        };
        let files = picture_files(&cache, None, &subject).unwrap();
        // The last one drawn (of an older Birch) is shown, to be drawn
        // again, unless the editor's own is of today's.
        save(&files.last, 40);
        let (rgba, current) = kept_tree_picture(&cache, None, &subject).unwrap();
        match &shipped {
            Some((shipped, true)) => assert_eq!((&rgba, current), (shipped, true)),
            _ => assert_eq!((rgba[0], current), (40, false)),
        }
        // Today's is shown as it is.
        save(&files.current, 90);
        let (rgba, current) = kept_tree_picture(&cache, None, &subject).unwrap();
        assert_eq!((rgba[0], current), (90, true));
        // Each species keeps its own.
        let oak = picture_files(&cache, None, &Subject::Species(Preset::Oak)).unwrap();
        assert_ne!(oak.last, files.last);
        assert_ne!(oak.current, files.current);
    }

    #[test]
    fn every_species_has_a_picture_that_comes_with_the_editor() {
        let atlas = image::load_from_memory(SHIPPED_PICTURES)
            .unwrap()
            .to_rgba8();
        let mut old = Vec::new();
        for preset in Preset::ALL {
            let Some((rgba, current)) = shipped_picture_in(&atlas, SHIPPED_PICTURE_LIST, preset)
            else {
                panic!(
                    "no picture of {} comes with the editor: run \
                     `draw_the_shipped_tree_pictures` (ignored) on a machine with a GPU",
                    preset.file_stem()
                );
            };
            let (width, height) = PICTURE_SIZE;
            assert_eq!(rgba.len(), (width * height * 4) as usize);
            if !current {
                old.push(preset.file_stem());
            }
        }
        // A changed species is shown as it was until the gallery draws it
        // again: fine for a while, but the first gallery should be today's.
        if !old.is_empty() {
            eprintln!(
                "the editor's pictures of {} are of an older tree: draw them again with \
                 `draw_the_shipped_tree_pictures` (ignored) on a machine with a GPU",
                old.join(", ")
            );
        }
        // A few hundred kilobytes, not megabytes, in the editor.
        assert!(
            SHIPPED_PICTURES.len() < 800_000,
            "{}",
            SHIPPED_PICTURES.len()
        );
    }

    #[test]
    fn a_shipped_picture_is_found_by_its_line_and_known_old_by_its_key() {
        let (width, height) = PICTURE_SIZE;
        let mut atlas = image::RgbaImage::new(SHIPPED_CELL.0 * SHIPPED_COLUMNS, SHIPPED_CELL.1);
        // The second cell is Birch's.
        for (x, y, pixel) in atlas.enumerate_pixels_mut() {
            let shade = if x >= SHIPPED_CELL.0 && x < SHIPPED_CELL.0 * 2 {
                90
            } else {
                10
            };
            *pixel = image::Rgba([shade, shade, shade, 255]);
            let _ = y;
        }
        let today = key(species_drawn_from(Preset::Birch));
        let list = format!("Oak -\nBirch {today}\n");
        let (rgba, current) = shipped_picture_in(&atlas, &list, Preset::Birch).unwrap();
        assert_eq!(
            (rgba.len(), rgba[0], current),
            ((width * height * 4) as usize, 90, true)
        );
        let (_, current) =
            shipped_picture_in(&atlas, "Oak -\nBirch 0123456789abcdef\n", Preset::Birch).unwrap();
        assert!(!current);
        // Never drawn, or not listed: none.
        assert!(shipped_picture_in(&atlas, &list, Preset::Oak).is_none());
        assert!(shipped_picture_in(&atlas, &list, Preset::Maple).is_none());
    }

    /// Draws the gallery's pictures of the species that come with the
    /// editor, into `assets/trees/pictures`: the ones not of today's tree,
    /// or those `AXCENITY_TREES` names (file stems, `Birch,Oak`), keeping
    /// the rest. `cargo test -p axcenity-editor --bin axcenity-editor
    /// draw_the_shipped_tree_pictures -- --ignored` on a machine with a GPU
    /// (on a software one, a few at a time, with
    /// `AXCENITY_PIPELINE_BUILDS=1`).
    #[test]
    #[ignore]
    fn draw_the_shipped_tree_pictures() {
        let instance = axcenity_render::adapters::instance();
        let Some((device, queue)) =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
                .ok()
                .and_then(|adapter| {
                    pollster::block_on(adapter.request_device(&Default::default())).ok()
                })
        else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/trees/pictures");
        let old = std::fs::read(folder.join("species.jpg"))
            .ok()
            .and_then(|bytes| image::load_from_memory(&bytes).ok())
            .map(|image| image.to_rgba8());
        let old_list = std::fs::read_to_string(folder.join("species.txt")).unwrap_or_default();
        let only: Option<String> = std::env::var("AXCENITY_TREES").ok();
        // Its own cache, kept between runs, so a run at a time can draw a
        // few.
        let cache = std::env::temp_dir().join("axcenity-shipped-tree-pictures");
        let rows = (Preset::ALL.len() as u32).div_ceil(SHIPPED_COLUMNS);
        let mut atlas = image::RgbImage::from_pixel(
            SHIPPED_CELL.0 * SHIPPED_COLUMNS,
            SHIPPED_CELL.1 * rows,
            image::Rgb([200, 210, 220]),
        );
        let mut list = String::new();
        let (width, height) = PICTURE_SIZE;
        for (i, preset) in Preset::ALL.into_iter().enumerate() {
            let stem = preset.file_stem();
            let kept = old
                .as_ref()
                .and_then(|old| shipped_picture_in(old, &old_list, preset));
            let draw = match &only {
                Some(only) => only.split(',').any(|name| name == stem),
                None => !matches!(kept, Some((_, true))),
            };
            let (rgba, line) = if draw {
                eprintln!("drawing {stem}");
                let subject = Subject::Species(preset);
                let rgba = tree_picture(&device, &queue, &cache, None, &subject).unwrap();
                (Some(rgba), key(species_drawn_from(preset)))
            } else {
                let line = old_list
                    .lines()
                    .find(|line| line.split(' ').next() == Some(stem.as_str()))
                    .and_then(|line| line.split(' ').nth(1))
                    .unwrap_or("-")
                    .to_owned();
                (kept.map(|(rgba, _)| rgba), line)
            };
            list.push_str(&format!("{stem} {line}\n"));
            let Some(rgba) = rgba else { continue };
            let picture = image::RgbaImage::from_raw(width, height, rgba).unwrap();
            let picture = image::DynamicImage::ImageRgba8(picture).to_rgb8();
            let (x, y) = (i as u32 % SHIPPED_COLUMNS, i as u32 / SHIPPED_COLUMNS);
            image::imageops::replace(
                &mut atlas,
                &picture,
                i64::from(x * SHIPPED_CELL.0),
                i64::from(y * SHIPPED_CELL.1),
            );
        }
        let quality = std::env::var("AXCENITY_JPEG_QUALITY")
            .ok()
            .and_then(|q| q.parse().ok())
            .unwrap_or(82);
        let mut file =
            std::io::BufWriter::new(std::fs::File::create(folder.join("species.jpg")).unwrap());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, quality)
            .encode_image(&atlas)
            .unwrap();
        std::fs::write(folder.join("species.txt"), list).unwrap();
    }
}
