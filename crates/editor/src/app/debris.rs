//! Insert ▸ Nature ▸ Rocks and wood: boulders, rocks, stones, pebbles,
//! slabs and outcrops, and sticks, branches and logs, each made from a
//! recipe (`.axdebris`) for one of six environments (forest, desert, snow,
//! riverbed, mountain, volcanic). The recipe, the model grown from it
//! (`.glb`, with its simpler copies as `_LOD1` and `_LOD2` objects) and its
//! three baked maps are written into the project's `assets/debris/` the
//! first time, so a piece loads, cooks, scatters and packs as any model
//! does (`docs/editor/debris.md`).
//!
//! The maps are baked from photographed stone and bark embedded here (the
//! debris set, the terrain's sand and snow, the trees' bark), so the
//! renderer draws each piece with three ordinary textures.
//!
//! Switching environment makes each piece's twin in the new environment
//! (same kind, seed, size and shape) and points everything that drew the
//! old one at it: parts, terrain foliage, scatter rules and scatter
//! palettes, as one step that undoes.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use axcenity_core::FoliageSource;
use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::debris::{self, DebrisRecipe, Environment, Kind, MapSet, Photo, Picture};
use axcenity_project::{ScatterPalette, scatter_palette_file_name};
use axcenity_terrain::brush::ScatterItem;

use axcenity_locale::{tr, tr_args};

use crate::debris_studio::{
    DebrisAction, DebrisDocument, Made, MadeStats, environment_icon, kind_icon,
};
use crate::widgets::Tip;

use super::*;
use crate::scatter_pane::{PaletteEntry, unique_name};

/// Where a project keeps its rocks and wood.
pub(crate) const DEBRIS_FOLDER: &str = "assets/debris";

/// A debris recipe file's extension.
pub(crate) const DEBRIS_EXTENSION: &str = "axdebris";

/// How many different pieces of each kind Insert cycles through, so two
/// boulders put side by side aren't the same rock.
pub(crate) const VARIANTS: u32 = 4;

/// The debris photographs (`assets/debris/textures/README.md`), by their
/// path in the repository.
macro_rules! debris_textures {
    ($($name:literal),*) => {
        [$(
            (concat!("assets/debris/textures/", $name, "_color.jpg"),
             include_bytes!(concat!("../../../../assets/debris/textures/", $name, "_color.jpg")).as_slice()),
            (concat!("assets/debris/textures/", $name, "_normal.jpg"),
             include_bytes!(concat!("../../../../assets/debris/textures/", $name, "_normal.jpg")).as_slice()),
            (concat!("assets/debris/textures/", $name, "_height_rough_ao.jpg"),
             include_bytes!(concat!("../../../../assets/debris/textures/", $name, "_height_rough_ao.jpg")).as_slice()),
        )*]
    };
}
const DEBRIS_TEXTURE_BYTES: [(&str, &[u8]); 18] = debris_textures!(
    "granite",
    "lichen",
    "sandstone",
    "basalt",
    "riverstone",
    "moss"
);

/// The embedded bytes of a photograph's map at `file` (a path in the
/// repository, as [`MapSet::files`] names it): the debris set's own, the
/// terrain's sand and snow, or the trees' bark.
pub(super) fn photo_bytes(file: &str) -> Option<&'static [u8]> {
    if let Some((_, bytes)) = DEBRIS_TEXTURE_BYTES
        .iter()
        .find(|(known, _)| *known == file)
    {
        return Some(bytes);
    }
    super::terrain::ground_texture_bytes(file)
        .or_else(|| super::trees::tree_texture_bytes(file.strip_prefix("assets/trees/")?))
}

/// Decodes a JPEG into a picture, at half size when `halve` (the trees'
/// bark is photographed far finer than a stick needs).
fn decode(bytes: &[u8], halve: bool) -> Option<Picture> {
    let mut image = image::load_from_memory(bytes).ok()?;
    if halve && image.width() >= 1024 && image.height() >= 1024 {
        image = image.resize_exact(
            image.width() / 2,
            image.height() / 2,
            image::imageops::FilterType::Triangle,
        );
    }
    let rgb = image.to_rgb8();
    Some(Picture {
        width: rgb.width(),
        height: rgb.height(),
        pixels: rgb.pixels().map(|pixel| pixel.0).collect(),
    })
}

/// The photograph `set`, decoded once a run and shared by every bake.
/// `None` when it can't be read (the bake then uses plain grey).
fn photo(set: MapSet) -> Option<Photo> {
    // `OnceLock` makes the map the first time it's asked for; the `Mutex`
    // lets the bake's threads share it.
    static PHOTOS: OnceLock<Mutex<HashMap<MapSet, Option<Arc<Photo>>>>> = OnceLock::new();
    let photos = PHOTOS.get_or_init(Default::default);
    let mut photos = photos
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let decoded = photos.entry(set).or_insert_with(|| {
        let halve = set.packing() == debris::Packing::Orm;
        let [color, normal, packed] = set.files().map(|file| decode(photo_bytes(file)?, halve));
        Some(Arc::new(Photo {
            color: color?,
            normal: normal?,
            packed: packed?,
            packing: set.packing(),
            tile: set.tile(),
        }))
    });
    decoded.as_deref().cloned()
}

/// `pixels` (rows from the top) as a JPEG file.
fn jpeg(width: u32, height: u32, pixels: &[[u8; 3]]) -> Result<Vec<u8>, String> {
    let raw: Vec<u8> = pixels.iter().flatten().copied().collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
        .encode(&raw, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|error| error.to_string())?;
    Ok(out)
}

/// The file stem of `kind`'s `variant`th piece in `environment`:
/// `ForestBoulder`, `ForestBoulder2`, ...
pub(crate) fn debris_stem(kind: Kind, environment: Environment, variant: u32) -> String {
    let stem = format!("{}{}", environment.name(), kind.file_stem());
    match variant {
        0 => stem,
        n => format!("{stem}{}", n + 1),
    }
}

/// The generator's piece a rule's `Models` entry names
/// (`assets/debris/ForestStick2.glb`), if it's one of the stems
/// [`debris_stem`] gives: its kind, environment and variant.
pub(crate) fn built_in_debris(entry: &str) -> Option<(Kind, Environment, u32)> {
    let stem = entry
        .trim()
        .strip_prefix(DEBRIS_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(".glb")?;
    Environment::ALL.into_iter().find_map(|environment| {
        let rest = stem.strip_prefix(environment.name())?;
        Kind::ALL.into_iter().find_map(|kind| {
            let number = rest.strip_prefix(kind.file_stem())?;
            let variant = match number {
                "" => 0,
                n => n.parse::<u32>().ok().filter(|&n| n >= 2)? - 1,
            };
            (variant < VARIANTS).then_some((kind, environment, variant))
        })
    })
}

/// The recipe of `kind`'s `variant`th piece in `environment`: its seed is
/// the variant.
pub(crate) fn variant_recipe(kind: Kind, environment: Environment, variant: u32) -> DebrisRecipe {
    DebrisRecipe {
        seed: u64::from(variant),
        ..DebrisRecipe::new(kind, environment)
    }
}

/// A piece's files in a project, and its model's size in units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DebrisFiles {
    /// The model's `MeshId`, relative to the project.
    pub mesh_id: String,
    pub size: Vector3,
    /// Whether the model and its maps were made just now (missing, or
    /// older than the recipe).
    pub grown: bool,
}

/// Makes sure `project` has the recipe `assets/debris/<stem>.axdebris`
/// (made by `make` when it's missing), the model grown from it and the
/// model's maps, and says where the model is. A recipe already there is
/// kept (it may have been edited) and its model made again when it's
/// newer.
pub(crate) fn debris_files_named(
    project: &Path,
    stem: &str,
    make: impl FnOnce() -> DebrisRecipe,
) -> Result<DebrisFiles, String> {
    let folder = project.join(DEBRIS_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let recipe_path = folder.join(format!("{stem}.{DEBRIS_EXTENSION}"));
    let model_path = folder.join(format!("{stem}.glb"));
    let (recipe, old_generator) = match std::fs::read_to_string(&recipe_path) {
        Ok(text) => (
            DebrisRecipe::from_json(&text)
                .map_err(|e| format!("`{stem}.{DEBRIS_EXTENSION}` {e}"))?,
            debris::made_with(&text) < debris::DEBRIS_GENERATOR_VERSION,
        ),
        Err(_) => {
            let recipe = make();
            std::fs::write(&recipe_path, recipe.to_json()).map_err(|e| e.to_string())?;
            (recipe, false)
        }
    };
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let maps_there = debris::map_files(stem)
        .iter()
        .all(|file| folder.join(file).is_file());
    let stale = !maps_there
        || old_generator
        || match (modified(&model_path), modified(&recipe_path)) {
            (Some(model), Some(recipe)) => model < recipe,
            _ => true,
        };
    let piece = debris::generate(&recipe);
    if stale {
        if old_generator {
            // Noted as made by this generator (the model is written after,
            // so it's newer than the recipe).
            std::fs::write(&recipe_path, recipe.to_json()).map_err(|e| e.to_string())?;
        }
        write_piece(&folder, stem, &recipe, &piece)?;
    }
    let size = piece
        .to_model(&recipe)
        .map_err(|e| format!("`{stem}.{DEBRIS_EXTENSION}` makes no model: {e}"))?
        .size;
    Ok(DebrisFiles {
        mesh_id: format!("{DEBRIS_FOLDER}/{stem}.glb"),
        size: Vector3::new(size[0], size[1], size[2]),
        grown: stale,
    })
}

/// Bakes `piece`'s maps and writes them and its model into `folder`.
fn write_piece(
    folder: &Path,
    stem: &str,
    recipe: &DebrisRecipe,
    piece: &debris::Debris,
) -> Result<debris::Baked, String> {
    let baked = debris::bake(piece, recipe, &photo);
    let [color, normal, orm] = debris::map_files(stem);
    for (file, pixels) in [
        (&color, &baked.color),
        (&normal, &baked.normal),
        (&orm, &baked.orm),
    ] {
        let bytes = jpeg(baked.width, baked.height, pixels)?;
        std::fs::write(folder.join(file), bytes).map_err(|e| e.to_string())?;
    }
    // One ORM picture is both glTF's occlusion map (red) and its
    // metal-roughness map (green and blue).
    let maps = vec![(
        debris::material_name(recipe).to_owned(),
        MaterialMaps {
            base_color: Some(color),
            normal: Some(normal),
            metal_rough: Some(orm.clone()),
            occlusion: Some(orm),
            ..MaterialMaps::default()
        },
    )];
    let glb = axcenity_mesh_edit::write_objects_glb(&piece.objects(recipe), &maps);
    std::fs::write(folder.join(format!("{stem}.glb")), glb).map_err(|e| e.to_string())?;
    Ok(baked)
}

/// How far up a piece standing in the ground takes the terrain's look
/// where it meets it (`TerrainBlend`, `docs/rendering/terrain-blend.md`):
/// an eighth of its height, 0.05 to 0.3, just enough to bed it in (more
/// read as grass smeared up a boulder's side). Sticks and branches get
/// a thin film, half their height (2 to 6 cm), so their ends and
/// underside settle into the soil instead of looking dropped on it; logs
/// lie on the ground rather than in it: none.
pub(super) fn terrain_blend(kind: Kind, height: f32) -> f64 {
    if matches!(kind, Kind::Stick | Kind::Branch) {
        f64::from(height / 2.0).clamp(0.06, 0.17)
    } else if kind == Kind::Log {
        0.0
    } else {
        f64::from(height / 8.0).clamp(0.05, MAX_TERRAIN_BLEND)
    }
}

/// The most [`terrain_blend`] gives.
const MAX_TERRAIN_BLEND: f64 = 0.3;

/// Makes every piece in `project` that an older generator made again, on
/// another thread (the files change, and the project's watcher reloads
/// them into the scene). Run when a project opens.
pub(in crate::app) fn refresh_old_debris(project: &Path) {
    let folder = project.join(DEBRIS_FOLDER);
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return;
    };
    let old: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != DEBRIS_EXTENSION {
                return None;
            }
            let text = std::fs::read_to_string(&path).ok()?;
            (debris::made_with(&text) < debris::DEBRIS_GENERATOR_VERSION)
                .then(|| path.file_stem()?.to_str().map(str::to_owned))
                .flatten()
        })
        .collect();
    if old.is_empty() {
        return;
    }
    let project = project.to_owned();
    let _ = std::thread::Builder::new()
        .name("old rocks and wood".to_owned())
        .spawn(move || {
            for stem in old {
                // Its recipe is there, so `make` isn't called.
                if let Err(err) = debris_files_named(&project, &stem, DebrisRecipe::default) {
                    log::warn!("couldn't make `{stem}` again: {err}");
                }
            }
        });
}

/// An inserted piece's MeshPart properties: its model and size, anchored,
/// and blended into the terrain (stone only).
pub(in crate::app) fn piece_properties(
    mesh_id: String,
    kind: Kind,
    size: Vector3,
) -> Vec<(&'static str, Value)> {
    let mut properties = vec![
        ("MeshId", Value::String(mesh_id)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(true)),
    ];
    let blend = terrain_blend(kind, size.y);
    if blend > 0.0 {
        properties.push(("TerrainBlend", Value::Number(blend)));
    }
    properties
}

/// Makes `recipe` into the project as `assets/debris/<stem>`: writes the
/// recipe, the model and its maps (the Debris Studio's every edit), and
/// returns the model with its maps in memory, for `Assets`.
pub(crate) fn make_into_project(
    project: &Path,
    stem: &str,
    recipe: &DebrisRecipe,
) -> Result<Made, String> {
    let started = Instant::now();
    let folder = project.join(DEBRIS_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::fs::write(
        folder.join(format!("{stem}.{DEBRIS_EXTENSION}")),
        recipe.to_json(),
    )
    .map_err(|e| e.to_string())?;
    let piece = debris::generate(recipe);
    let baked = write_piece(&folder, stem, recipe, &piece)?;
    let model = model_with_maps(&piece, recipe, &baked)?;
    let size = model.size;
    Ok(Made {
        model,
        stats: MadeStats {
            triangles: piece.triangles(),
            texture: piece.texture_size(),
            size,
            seconds: started.elapsed().as_secs_f32(),
        },
    })
}

/// `recipe`'s piece as a model with its maps baked, only in memory (a
/// picture of it, `asset_browser/look.rs`).
pub(crate) fn debris_model_in_memory(
    recipe: &DebrisRecipe,
) -> Result<axcenity_assets::Model, String> {
    let piece = debris::generate(recipe);
    let baked = debris::bake(&piece, recipe, &photo);
    model_with_maps(&piece, recipe, &baked)
}

/// `piece` as a model with `baked` as its material's maps, in memory, as
/// loading its written `.glb` would give.
fn model_with_maps(
    piece: &debris::Debris,
    recipe: &DebrisRecipe,
    baked: &debris::Baked,
) -> Result<axcenity_assets::Model, String> {
    use axcenity_assets::{Channel, ChannelTexture, Image};
    let mut model = piece.to_model(recipe).map_err(|e| e.to_string())?;
    let image = |pixels: &[[u8; 3]]| {
        let rgba = pixels
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        Arc::new(Image::new(baked.width, baked.height, rgba))
    };
    let (color, normal, orm) = (image(&baked.color), image(&baked.normal), image(&baked.orm));
    let dress = |material: &mut axcenity_assets::ModelMaterial| {
        material.base_color_texture = Some(color.clone());
        material.normal_texture = Some(normal.clone());
        material.roughness_texture = Some(ChannelTexture::new(orm.clone(), Channel::Green));
        material.occlusion_texture = Some(ChannelTexture::new(orm.clone(), Channel::Red));
    };
    for primitive in &mut model.primitives {
        dress(&mut primitive.material);
        for copy in &mut primitive.lods {
            dress(&mut copy.material);
        }
    }
    Ok(model)
}

/// The recipe a debris model was made from, read from
/// `assets/debris/<Name>.axdebris` beside `assets/debris/<Name>.glb`, and
/// the model's stem.
pub(crate) fn recipe_of(project: &Path, mesh_id: &str) -> Option<(String, DebrisRecipe)> {
    let stem = mesh_id
        .strip_prefix(&format!("{DEBRIS_FOLDER}/"))?
        .strip_suffix(".glb")?;
    if stem.contains('/') {
        return None;
    }
    let path = project
        .join(DEBRIS_FOLDER)
        .join(format!("{stem}.{DEBRIS_EXTENSION}"));
    let recipe = DebrisRecipe::from_json(&std::fs::read_to_string(path).ok()?).ok()?;
    Some((stem.to_owned(), recipe))
}

/// The stem of `stem`'s twin in `to`: its environment's name swapped
/// (`ForestBoulder2` → `SnowBoulder2`), or `to`'s name added to a name of
/// its own (`MyRock` → `MyRockSnow`).
pub(crate) fn twin_stem(stem: &str, from: Environment, to: Environment) -> String {
    match stem.strip_prefix(from.name()) {
        Some(rest) => format!("{}{rest}", to.name()),
        None => {
            // A twin of a twin swaps the name it was given back.
            let base = Environment::ALL
                .iter()
                .find_map(|env| stem.strip_suffix(env.name()))
                .filter(|base| !base.is_empty())
                .unwrap_or(stem);
            format!("{base}{}", to.name())
        }
    }
}

/// One piece of a "Rocks and Wood" scatter palette: a kind, how many
/// variants of it, and how it's placed.
struct PaletteKind {
    kind: Kind,
    variants: u32,
    weight: f32,
    scale: (f32, f32),
    collide: bool,
    sink: f32,
}

/// A natural floor's mix: mostly pebbles and stones, some sticks, a few
/// rocks and branches, a rare boulder. Weights are per variant.
const PALETTE_KINDS: [PaletteKind; 6] = [
    PaletteKind {
        kind: Kind::Pebble,
        variants: 2,
        weight: 5.0,
        scale: (0.6, 1.6),
        collide: false,
        sink: 0.02,
    },
    PaletteKind {
        kind: Kind::Stone,
        variants: 2,
        weight: 3.0,
        scale: (0.6, 1.4),
        collide: false,
        sink: 0.04,
    },
    PaletteKind {
        kind: Kind::Stick,
        variants: 2,
        weight: 2.0,
        scale: (0.7, 1.3),
        collide: false,
        sink: 0.02,
    },
    PaletteKind {
        kind: Kind::Rock,
        variants: 2,
        weight: 0.8,
        scale: (0.7, 1.3),
        collide: true,
        sink: 0.1,
    },
    PaletteKind {
        kind: Kind::Branch,
        variants: 1,
        weight: 0.6,
        scale: (0.8, 1.2),
        collide: false,
        sink: 0.05,
    },
    PaletteKind {
        kind: Kind::Boulder,
        variants: 1,
        weight: 0.15,
        scale: (0.8, 1.25),
        collide: true,
        sink: 0.3,
    },
];

/// The name of a new "Rocks and Wood" palette for `environment`.
pub(crate) fn debris_palette_name(environment: Environment) -> String {
    format!("{} Rocks and Wood", environment.name())
}

/// Writes the models a "Rocks and Wood" palette for `environment` scatters
/// into `project` and makes the palette, called `name`: pebbles, stones,
/// sticks, rocks, a branch and a boulder, each lying to the slope.
pub(crate) fn debris_palette(
    project: &Path,
    environment: Environment,
    name: &str,
) -> Result<ScatterPalette, String> {
    let mut items = Vec::new();
    for entry in &PALETTE_KINDS {
        for variant in 0..entry.variants {
            let stem = debris_stem(entry.kind, environment, variant);
            let files = debris_files_named(project, &stem, || {
                variant_recipe(entry.kind, environment, variant)
            })?;
            items.push(ScatterItem {
                weight: entry.weight,
                min_scale: entry.scale.0,
                max_scale: entry.scale.1,
                collide: entry.collide,
                align_to_slope: 1.0,
                sink: entry.sink,
                ..ScatterItem::new(FoliageSource::Model(files.mesh_id))
            });
        }
    }
    Ok(ScatterPalette {
        // Small things, close together: about one every 1.5 square units
        // where the brush is at full strength.
        density: 60.0,
        spacing: 0.4,
        items,
        ..ScatterPalette::new(name)
    })
}

/// What a switch to another environment changes: each old model's twin.
#[derive(Clone, Debug, Default)]
struct Twins {
    /// Old `MeshId` → new `MeshId`, and the old and new model sizes.
    by_mesh: BTreeMap<String, (String, [f32; 3], [f32; 3])>,
}

impl Twins {
    fn get(&self, mesh_id: &str) -> Option<&str> {
        self.by_mesh.get(mesh_id).map(|(new, _, _)| new.as_str())
    }

    /// A `;`-separated list of models with every old model swapped, or
    /// `None` when none of them is.
    fn swap_list(&self, list: &str) -> Option<String> {
        let mut changed = false;
        let entries: Vec<String> = list
            .split(';')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| match self.get(entry) {
                Some(new) => {
                    changed = true;
                    new.to_owned()
                }
                None => entry.to_owned(),
            })
            .collect();
        changed.then(|| entries.join("; "))
    }
}

/// What the Rocks and wood menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum DebrisChoice {
    /// Insert a piece of this kind.
    Insert(Kind),
    /// Make new pieces for this environment.
    Environment(Environment),
    /// A new "Rocks and Wood" scatter palette for this environment.
    Palette(Environment),
    /// Turn the scene's rocks and wood into this environment's.
    Switch(Environment),
    /// Open the Debris Studio tab.
    Studio,
}

/// Insert ▸ Nature ▸ Rocks and wood: the environment new pieces are for,
/// the kinds, a scatter palette and switching the scene. `environment` is
/// the one picked now.
pub(in crate::app) fn rocks_and_wood_menu(
    ui: &mut egui::Ui,
    environment: Environment,
) -> Option<DebrisChoice> {
    let mut choice = None;
    crate::widgets::menu_button(ui, Some(icons::MOUNTAINS), tr("Rocks and wood"), |ui| {
        ui.label(
            egui::RichText::new(tr("Made for"))
                .size(theme::type_scale::SMALL)
                .weak(),
        );
        for env in Environment::ALL {
            let label = format!("{}  {}", environment_icon(env), tr(env.name()));
            if ui
                .radio(env == environment, label)
                .tip(tr(env.description()))
                .clicked()
            {
                choice = Some(DebrisChoice::Environment(env));
            }
        }
        ui.separator();
        for kind in Kind::ALL {
            if ui
                .button(theme::menu_item(ui.ctx(), kind_icon(kind), tr(kind.name())))
                .tip(tr(kind.description()))
                .clicked()
            {
                choice = Some(DebrisChoice::Insert(kind));
                ui.close();
            }
        }
        ui.separator();
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::GRAINS,
                tr_args(
                    "Scatter palette for {where}",
                    &[("where", &tr(environment.name()))],
                ),
            ))
            .tip(tr(
                "Make a Scatter palette of pebbles, stones, sticks, rocks, a branch and a \
                 boulder for this environment, to paint onto the terrain.",
            ))
            .clicked()
        {
            choice = Some(DebrisChoice::Palette(environment));
            ui.close();
        }
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::SWAP,
                tr_args(
                    "Switch all to {where}",
                    &[("where", &tr(environment.name()))],
                ),
            ))
            .tip(tr(
                "Turn every rock and stick in the scene, on the terrain and in your scatter \
                 palettes into the same piece made for this environment. Undo puts them back.",
            ))
            .clicked()
        {
            choice = Some(DebrisChoice::Switch(environment));
            ui.close();
        }
        ui.separator();
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::SLIDERS_HORIZONTAL,
                tr("Debris Studio…"),
            ))
            .tip(tr(
                "Shape a rock or piece of wood with a few sliders and a live preview. Every \
                 copy in the scene changes with it.",
            ))
            .clicked()
        {
            choice = Some(DebrisChoice::Studio);
            ui.close();
        }
    });
    choice
}

impl EditorApp {
    /// The environment new rocks and wood are made for: the one picked in
    /// Insert ▸ Nature, else the one most of the scene's debris is in
    /// (Forest when it has none).
    pub(in crate::app) fn debris_environment(&self) -> Environment {
        if let Some(picked) = self.debris_environment {
            return picked;
        }
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return Environment::Forest;
        };
        let mut counts: BTreeMap<String, (usize, Environment)> = BTreeMap::new();
        for mesh_id in self.debris_models_in_scene() {
            if let Some((_, recipe)) = recipe_of(&project, &mesh_id) {
                let entry = counts
                    .entry(recipe.environment.name().to_owned())
                    .or_insert((0, recipe.environment));
                entry.0 += 1;
            }
        }
        counts
            .into_values()
            .max_by_key(|(count, _)| *count)
            .map_or(Environment::Forest, |(_, environment)| environment)
    }

    /// The Debris Studio tab: draws it, makes the open recipe again when
    /// it changed, and hands each piece made to `Assets`.
    pub(in crate::app) fn debris_studio_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&eframe::egui_wgpu::RenderState>,
    ) {
        self.debris_studio_frame();
        let action = self.debris_studio.show(ui, render_state, &self.assets);
        if let Some(action) = action {
            self.debris_action(action);
        }
        self.debris_studio_frame();
    }

    /// Takes in a piece made and starts making the recipe again if it
    /// changed since.
    pub(in crate::app) fn debris_studio_frame(&mut self) {
        if let Some(result) = self.debris_studio.take_made() {
            self.take_made_debris(result);
        }
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let Some(stem) = self.debris_studio.document.as_ref().map(|d| d.stem.clone()) else {
            return;
        };
        if let Some(recipe) = self.debris_studio.needs_making().cloned() {
            // The size the copies have now, before the file is written over.
            if self.debris_studio.model_size.is_none()
                && project
                    .join(DEBRIS_FOLDER)
                    .join(format!("{stem}.glb"))
                    .is_file()
                && let axcenity_assets::Slot::Ready(model) = self
                    .assets
                    .model_slot(&format!("{DEBRIS_FOLDER}/{stem}.glb"))
            {
                self.debris_studio.model_size = Some(model.size);
            }
            self.debris_studio.start_making(recipe, move |recipe| {
                make_into_project(&project, &stem, recipe)
            });
        }
    }

    /// Shows a piece made: in the preview, and in every copy in the scene,
    /// each resized as the model was (keeping its own scale).
    fn take_made_debris(&mut self, result: Result<Made, String>) {
        let made = match result {
            Ok(made) => made,
            Err(why) => {
                self.debris_studio.error = Some(why);
                return;
            }
        };
        let Some(document) = &self.debris_studio.document else {
            return;
        };
        let mesh_id = document.mesh_id();
        self.debris_studio.error = None;
        self.debris_studio.stats = Some(made.stats);
        let new_size = made.model.size;
        let old_size = self.debris_studio.model_size.replace(new_size);
        let model = self.assets.insert(&mesh_id, made.model);
        self.debris_studio.viewer.show_model_again(&mesh_id, &model);
        if let Some(old_size) = old_size {
            // Kept where they lie: a rock has no foot to keep.
            self.resize_trees(&mesh_id, (old_size, [0.0; 3]), (new_size, [0.0; 3]));
        }
    }

    /// Opens the Debris Studio tab: on the selected piece's recipe when a
    /// rock or stick is selected, else the picker.
    pub(in crate::app) fn open_debris_studio(&mut self) {
        self.layout.open(Pane::DebrisStudio);
        self.list_debris_recipes();
        let selected = self
            .selected
            .and_then(|id| self.world.get(id))
            .and_then(|instance| instance.property("MeshId"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(mesh_id) = selected
            && let Some(project) = self.project.as_ref().map(|p| p.folder.clone())
            && let Some((stem, recipe)) = recipe_of(&project, &mesh_id)
        {
            self.debris_studio.open(DebrisDocument::new(stem, recipe));
        } else if self.debris_studio.document.is_none() {
            self.debris_studio.environment = self.debris_environment();
        }
    }

    /// The project's debris recipes, for the picker.
    fn list_debris_recipes(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let mut recipes: Vec<(String, String)> = std::fs::read_dir(project.join(DEBRIS_FOLDER))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != DEBRIS_EXTENSION {
                    return None;
                }
                let stem = path.file_stem()?.to_string_lossy().into_owned();
                let recipe = DebrisRecipe::from_json(&std::fs::read_to_string(&path).ok()?).ok()?;
                Some((stem, recipe.title()))
            })
            .collect();
        recipes.sort();
        self.debris_studio.recipes = recipes;
    }

    /// Opens `kind` in `environment` in the Debris Studio: the recipe the
    /// selected piece's twin there would have, else the kind's first.
    fn open_debris_kind(&mut self, kind: Kind, environment: Environment) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            self.output.warning(
                "A rock's or stick's recipe is saved in the project: save the project first.",
            );
            return;
        };
        // The open piece's twin keeps its seed, size and shape.
        let (stem, recipe) = match &self.debris_studio.document {
            Some(open) if open.recipe.kind == kind => (
                twin_stem(&open.stem, open.recipe.environment, environment),
                DebrisRecipe {
                    environment,
                    ..open.recipe.clone()
                },
            ),
            _ => (
                debris_stem(kind, environment, 0),
                variant_recipe(kind, environment, 0),
            ),
        };
        let path = project
            .join(DEBRIS_FOLDER)
            .join(format!("{stem}.{DEBRIS_EXTENSION}"));
        let recipe = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| DebrisRecipe::from_json(&text).ok())
            .unwrap_or(recipe);
        self.debris_environment = Some(environment);
        self.debris_studio.open(DebrisDocument::new(stem, recipe));
        self.list_debris_recipes();
    }

    /// Does what the Debris Studio asked.
    pub(in crate::app) fn debris_action(&mut self, action: DebrisAction) {
        match action {
            DebrisAction::Open(kind, environment) => self.open_debris_kind(kind, environment),
            DebrisAction::OpenStem(stem) => {
                let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
                    return;
                };
                let mesh_id = format!("{DEBRIS_FOLDER}/{stem}.glb");
                if let Some((stem, recipe)) = recipe_of(&project, &mesh_id) {
                    self.debris_studio.open(DebrisDocument::new(stem, recipe));
                }
            }
            DebrisAction::Insert => {
                let Some(document) = &self.debris_studio.document else {
                    return;
                };
                let (mesh_id, kind) = (document.mesh_id(), document.recipe.kind);
                let size = match self.assets.model_slot(&mesh_id) {
                    axcenity_assets::Slot::Ready(model) => model.size,
                    _ => debris::generate(&document.recipe)
                        .to_model(&document.recipe)
                        .map(|model| model.size)
                        .unwrap_or([1.0; 3]),
                };
                let near = self.selected;
                let size = Vector3::new(size[0], size[1], size[2]);
                self.insert_named(
                    Insertable::MeshPart,
                    near,
                    kind.name(),
                    piece_properties(mesh_id, kind, size),
                );
            }
            DebrisAction::Close => {
                self.debris_studio.close();
                self.list_debris_recipes();
            }
        }
    }

    /// Does what the Rocks and wood menu asked for.
    pub(in crate::app) fn debris_choice(&mut self, choice: DebrisChoice, near: Option<InstanceId>) {
        match choice {
            DebrisChoice::Insert(kind) => self.insert_debris(kind, near),
            DebrisChoice::Environment(environment) => {
                self.debris_environment = Some(environment);
            }
            DebrisChoice::Palette(environment) => self.new_debris_palette(environment),
            DebrisChoice::Switch(environment) => self.switch_debris_environment(environment),
            DebrisChoice::Studio => self.open_debris_studio(),
        }
    }

    /// Every debris model the scene draws (parts, terrain foliage, scatter
    /// rules), once each, sorted.
    fn debris_models_in_scene(&self) -> Vec<String> {
        let prefix = format!("{DEBRIS_FOLDER}/");
        let mut found = std::collections::BTreeSet::new();
        let root = self.world.root();
        for id in self.world.descendants(root) {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            if let Some(mesh_id) = instance.property("MeshId").and_then(Value::as_str)
                && mesh_id.starts_with(&prefix)
            {
                found.insert(mesh_id.to_owned());
            }
            if let Some(list) = instance.property("Models").and_then(Value::as_str) {
                for entry in list.split(';').map(str::trim) {
                    if entry.starts_with(&prefix) {
                        found.insert(entry.to_owned());
                    }
                }
            }
            if let Some(data) = self.world.terrain(id) {
                for item in data.foliage() {
                    if let FoliageSource::Model(path) = &item.source
                        && path.starts_with(&prefix)
                    {
                        found.insert(path.clone());
                    }
                }
            }
        }
        found.into_iter().collect()
    }

    /// Inserts a piece of `kind` for the environment picked in Insert ▸
    /// Nature in front of the camera, writing its files into the project
    /// first. Each insert of a kind takes the next of its variants.
    pub(in crate::app) fn insert_debris(&mut self, kind: Kind, near: Option<InstanceId>) {
        let Some(files) = self.debris_files_for(kind) else {
            return;
        };
        self.insert_named(
            Insertable::MeshPart,
            near,
            kind.name(),
            piece_properties(files.mesh_id, kind, files.size),
        );
    }

    /// A piece of `kind` dropped on `foot` (its middle over it, its
    /// bottom on it), turned `yaw` degrees about the vertical: the Place
    /// panel's Rocks and wood, a variant each time as Insert's. One undo
    /// step, selected; false when its files couldn't be written (the
    /// Console says why).
    pub(in crate::app) fn put_debris(
        &mut self,
        kind: Kind,
        foot: axcenity_render::glam::DVec3,
        yaw: f64,
    ) -> bool {
        if self.playing() {
            return false;
        }
        let Some(files) = self.debris_files_for(kind) else {
            return false;
        };
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        let mut properties = piece_properties(files.mesh_id, kind, files.size);
        properties.push((
            "Position",
            Value::Vector3(Vector3::new(
                tidy(foot.x),
                tidy(foot.y + f64::from(files.size.y) / 2.0),
                tidy(foot.z),
            )),
        ));
        properties.push((
            "Orientation",
            Value::Vector3(Vector3::new(0.0, tidy(yaw.rem_euclid(360.0)), 0.0)),
        ));
        self.insert_named(Insertable::MeshPart, None, kind.name(), properties);
        true
    }

    /// The files of the next variant of `kind` for the environment picked
    /// in Insert ▸ Nature, written into the project first; `None` (the
    /// Console says why) with no project or when they can't be written.
    fn debris_files_for(&mut self, kind: Kind) -> Option<DebrisFiles> {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A rock's or stick's model is written into the project: save the project \
                 first, then insert it again.",
            );
            return None;
        };
        let environment = self.debris_environment();
        // The next variant: how many of this kind the scene has already.
        let used = self
            .debris_models_in_scene()
            .iter()
            .filter(|mesh_id| {
                (0..VARIANTS).any(|variant| {
                    **mesh_id
                        == format!(
                            "{DEBRIS_FOLDER}/{}.glb",
                            debris_stem(kind, environment, variant)
                        )
                })
            })
            .count();
        let variant = self
            .debris_inserts
            .get(&(kind, environment))
            .copied()
            .unwrap_or(0)
            .max(used as u32)
            % VARIANTS;
        self.debris_inserts.insert((kind, environment), variant + 1);
        let stem = debris_stem(kind, environment, variant);
        let started = Instant::now();
        let files = match debris_files_named(&project, &stem, || {
            variant_recipe(kind, environment, variant)
        }) {
            Ok(files) => files,
            Err(err) => {
                self.output.error(format!(
                    "Could not write the {}'s files: {err}",
                    kind.name()
                ));
                return None;
            }
        };
        if files.grown {
            self.output.info(format!(
                "Made `{}` and its textures from its recipe beside it in {:.1} s.",
                files.mesh_id,
                started.elapsed().as_secs_f32()
            ));
        }
        Some(files)
    }

    /// Makes a "Rocks and Wood" scatter palette for `environment` (writing
    /// its models first) and shows it in the Scatter panel.
    pub(in crate::app) fn new_debris_palette(&mut self, environment: Environment) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("A palette is saved in the project: save the project first.");
            return;
        };
        self.refresh_scatter_palettes();
        self.save_scatter_palette();
        let name = unique_name(
            &self.scatter.palettes,
            &debris_palette_name(environment),
            None,
        );
        let started = Instant::now();
        let palette = match debris_palette(&project, environment, &name) {
            Ok(palette) => palette,
            Err(err) => {
                self.output
                    .error(format!("Could not make the rocks and wood: {err}"));
                return;
            }
        };
        self.output.info(format!(
            "Made the palette `{name}` ({:.1} s). Paint it onto the terrain with the Scatter \
             panel's brush.",
            started.elapsed().as_secs_f32()
        ));
        // A project with no palettes yet shows one empty, unsaved one: the
        // new palette takes its place.
        if self.scatter.palettes.len() == 1
            && self.scatter.palettes[0].file.is_none()
            && self.scatter.palettes[0].palette.items.is_empty()
        {
            self.scatter.palettes.clear();
        }
        self.scatter.palettes.push(PaletteEntry {
            file: None,
            palette,
        });
        self.scatter.current = self.scatter.palettes.len() - 1;
        self.scatter.dirty = true;
        self.save_scatter_palette();
        self.open_scatter();
    }

    /// Turns every rock and stick the scene draws, and every scatter
    /// palette's, into its twin in `to`, as one step that undoes. Says what
    /// it changed in Output.
    pub(in crate::app) fn switch_debris_environment(&mut self, to: Environment) {
        if self.playing() {
            return;
        }
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Rocks and wood live in the project: save the project first.");
            return;
        };
        self.debris_environment = Some(to);
        self.refresh_scatter_palettes();
        self.save_scatter_palette();
        // Every debris model in use: the scene's and the palettes'.
        let mut models = self.debris_models_in_scene();
        let prefix = format!("{DEBRIS_FOLDER}/");
        for entry in &self.scatter.palettes {
            for item in &entry.palette.items {
                if let FoliageSource::Model(path) = &item.source
                    && path.starts_with(&prefix)
                    && !models.contains(path)
                {
                    models.push(path.clone());
                }
            }
        }
        models.sort();
        let started = Instant::now();
        let mut twins = Twins::default();
        let mut problems = Vec::new();
        for mesh_id in models {
            let Some((stem, recipe)) = recipe_of(&project, &mesh_id) else {
                continue;
            };
            if recipe.environment == to {
                continue;
            }
            let old_size = debris::generate(&recipe)
                .to_model(&recipe)
                .map(|model| model.size)
                .unwrap_or([1.0; 3]);
            let new_stem = twin_stem(&stem, recipe.environment, to);
            let twin = DebrisRecipe {
                environment: to,
                ..recipe
            };
            match debris_files_named(&project, &new_stem, || twin) {
                Ok(files) => {
                    let new_size = [files.size.x, files.size.y, files.size.z];
                    twins
                        .by_mesh
                        .insert(mesh_id, (files.mesh_id, old_size, new_size));
                }
                Err(err) => problems.push(format!("{stem}: {err}")),
            }
        }
        for problem in &problems {
            self.output
                .error(format!("Could not make a twin in {}: {problem}", to.name()));
        }
        if twins.by_mesh.is_empty() {
            if problems.is_empty() {
                self.output.info(format!(
                    "Nothing to change: every rock and stick is {} already.",
                    to.name()
                ));
            }
            return;
        }
        let before = self.world.clone();
        let changed = self.swap_debris_in_world(&twins);
        let texts = self.swap_debris_in_palettes(&project, &twins, to);
        let palettes = texts.iter().filter(|text| text.after.is_some()).count();
        self.history.record_world_and_files(
            &mut self.world,
            format!("Switch rocks and wood to {}", to.name()),
            before,
            texts,
        );
        // The palettes changed on disk: read them again.
        self.scatter.read_for = None;
        self.refresh_scatter_palettes();
        self.output.info(format!(
            "Switched rocks and wood to {} in {:.1} s: {changed} in the scene, {palettes} \
             scatter palette(s). Undo puts them back.",
            to.name(),
            started.elapsed().as_secs_f32()
        ));
    }

    /// Points every part, terrain foliage item and scatter rule drawing an
    /// old model at its twin. Returns how many objects and foliage items
    /// it changed.
    fn swap_debris_in_world(&mut self, twins: &Twins) -> usize {
        let root = self.world.root();
        let mut changed = 0;
        for id in self.world.descendants(root) {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            let mesh = instance
                .property("MeshId")
                .and_then(Value::as_str)
                .and_then(|mesh_id| twins.by_mesh.get(mesh_id))
                .cloned();
            let size = match instance.property("Size") {
                Some(Value::Vector3(size)) => Some(*size),
                _ => None,
            };
            let list = instance
                .property("Models")
                .and_then(Value::as_str)
                .and_then(|list| twins.swap_list(list));
            if let Some((new, old_size, new_size)) = mesh {
                let _ = self.world.set_property(id, "MeshId", Value::String(new));
                // Each part keeps its own scale of the model.
                if let Some(size) = size {
                    let scale = |axis: usize, value: f32| {
                        if old_size[axis].abs() < 1e-6 {
                            value
                        } else {
                            value * new_size[axis] / old_size[axis]
                        }
                    };
                    let resized =
                        Vector3::new(scale(0, size.x), scale(1, size.y), scale(2, size.z));
                    let _ = self.world.set_property(id, "Size", Value::Vector3(resized));
                }
                changed += 1;
            }
            if let Some(list) = list {
                let _ = self.world.set_property(id, "Models", Value::String(list));
                changed += 1;
            }
            let swaps_foliage = self.world.terrain(id).is_some_and(|data| {
                data.foliage().iter().any(|item| {
                    matches!(&item.source, FoliageSource::Model(path) if twins.get(path).is_some())
                })
            });
            if swaps_foliage && let Some(data) = self.world.terrain_mut(id) {
                for item in data.foliage_mut() {
                    if let FoliageSource::Model(path) = &item.source
                        && let Some(new) = twins.get(path)
                    {
                        item.source = FoliageSource::Model(new.to_owned());
                        changed += 1;
                    }
                }
            }
        }
        changed
    }

    /// Rewrites each scatter palette that places an old model to place its
    /// twin (renaming "Forest Rocks and Wood" to "Snow Rocks and Wood" when
    /// that name is free), and returns the files' changes for the undo
    /// step.
    fn swap_debris_in_palettes(
        &mut self,
        project: &Path,
        twins: &Twins,
        to: Environment,
    ) -> Vec<crate::history::TextChange> {
        let folder = project.join(axcenity_project::WORLD_PRESETS_FOLDER);
        let relative = |file: &Path| -> String {
            file.strip_prefix(project)
                .unwrap_or(file)
                .to_string_lossy()
                .replace('\\', "/")
        };
        let mut texts = Vec::new();
        let names: Vec<String> = self
            .scatter
            .palettes
            .iter()
            .map(|entry| entry.palette.name.clone())
            .collect();
        for index in 0..self.scatter.palettes.len() {
            let entry = &self.scatter.palettes[index];
            let Some(file) = entry.file.clone() else {
                continue;
            };
            let mut palette = entry.palette.clone();
            let mut changed = false;
            for item in &mut palette.items {
                if let FoliageSource::Model(path) = &item.source
                    && let Some(new) = twins.get(path)
                {
                    item.source = FoliageSource::Model(new.to_owned());
                    changed = true;
                }
            }
            if !changed {
                continue;
            }
            let before = std::fs::read_to_string(&file).ok();
            let renamed = Environment::ALL.iter().find_map(|from| {
                let rest = palette.name.strip_prefix(from.name())?;
                let name = format!("{}{rest}", to.name());
                let taken = names.iter().any(|other| other.eq_ignore_ascii_case(&name));
                (!taken).then_some(name)
            });
            let mut new_file = file.clone();
            if let Some(name) = renamed {
                palette.name = name;
                new_file = folder.join(scatter_palette_file_name(&palette.name));
            }
            let text = palette.to_json();
            if new_file != file {
                let _ = std::fs::remove_file(&file);
                texts.push(crate::history::TextChange {
                    path: relative(&file),
                    before: before.clone(),
                    after: None,
                });
                texts.push(crate::history::TextChange {
                    path: relative(&new_file),
                    before: None,
                    after: Some(text.clone()),
                });
            } else {
                texts.push(crate::history::TextChange {
                    path: relative(&file),
                    before,
                    after: Some(text.clone()),
                });
            }
            if let Err(err) = std::fs::write(&new_file, &text) {
                self.output.error(format!(
                    "Could not save the scatter palette {}: {err}",
                    new_file.display()
                ));
            }
            self.scatter.palettes[index] = PaletteEntry {
                file: Some(new_file),
                palette,
            };
        }
        texts
    }
}

/// Every photograph's colour map size, decoding each (for the tests).
#[cfg(test)]
pub(crate) fn every_photo_decodes() -> Vec<(MapSet, u32, u32)> {
    MapSet::ALL
        .iter()
        .map(|&set| {
            let photo = photo(set).unwrap_or_else(|| panic!("{set:?} doesn't decode"));
            (set, photo.color.width, photo.color.height)
        })
        .collect()
}

#[cfg(test)]
#[path = "debris_tests.rs"]
mod tests;
