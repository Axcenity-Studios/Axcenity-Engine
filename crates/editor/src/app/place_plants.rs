//! The Place panel's Plants group (`place_browser.rs`): a tile per tree
//! species Insert ▸ Nature grows (`tree::Preset`), by kind (trees, shrubs,
//! palms and desert plants), with the Tree Studio gallery's picture of the
//! tree it starts as (`tree_studio/gallery.rs`, drawn once on a thread and
//! cached) and how tall it grows on it ([`tree_height`], its recipe's
//! height: trees are placed at their real size, an Oak 23 m). Armed, a
//! blueprint stand-in that tall stands on the ground under the mouse (the
//! tree is only grown when it's placed), and the ground is found through
//! the crowns of the trees already there; a click grows its model into
//! the project the first time, as Insert's does, and stands the tree
//! there ([`EditorApp::put_tree`]).
//!
//! Under Garden plants, the built-in bed perennials (`assets/plants/`,
//! drawn by its `bake.py`): lavender, hostas, fountain grass. Armed, the
//! plant itself is its ghost; a click writes its model into the project
//! the first time and stands it there ([`EditorApp::put_garden_plant`]).
//!
//! Under Topiary, clipped shapes in the hedges' leaves (`hedge::topiary`):
//! box balls, a box cone and a box spiral, a yew cone and a box lollipop
//! on a bare stem. Each is grown the first time it's placed into the
//! project's hedge folder (`assets/hedges/`, beside the hedges' maps),
//! then placed as the garden plants are.

use std::sync::OnceLock;

use axcenity_locale::tr_key;
use axcenity_procedural::hedge::{HedgeLook, Topiary};
use axcenity_procedural::tree::{Preset, TreeRecipe};
use axcenity_render::glam::DVec3;

use super::trees::tree_files;
use super::*;

/// What a Plants tile's id starts with.
pub(in crate::app) const TREE: &str = "tree:";

/// What a Garden plants tile's id starts with (as the picture's path,
/// `asset_browser/look.rs`'s `GARDEN`).
pub(in crate::app) const GARDEN: &str = "garden:";

/// A built-in bed plant the Plants group lists under Garden plants, or a
/// topiary shape it lists under Topiary.
pub(in crate::app) struct GardenPlant {
    /// Its tile's id (`garden:Lavender`).
    pub id: &'static str,
    /// Its model in a project.
    pub model: &'static str,
    /// Its name in English.
    pub name: &'static str,
    pub about: &'static str,
    /// The section it's listed under.
    pub section: &'static str,
    /// A topiary's shape, grown into the project when it's first placed
    /// (`None`: one of the editor's own models, `terrain/plants.rs`).
    pub cut: Option<Cut>,
    /// The pot it's planted in (`None`: in the ground).
    pub pot: Option<Pot>,
}

/// A pot a garden plant is planted in: one of the editor's own models,
/// and how high its soil is from its foot, metres.
#[derive(Clone, Copy)]
pub(in crate::app) struct Pot {
    pub model: &'static str,
    pub soil: f32,
}

/// The terracotta pot (`bake.py`'s `TERRACOTTA_SOIL`).
const TERRACOTTA: Pot = Pot {
    model: "assets/plants/TerracottaPot.glb",
    soil: 0.27,
};

/// The square planter, its soil 3 cm under its 42 cm rim.
const PLANTER: Pot = Pot {
    model: "assets/plants/SquarePlanter.glb",
    soil: 0.39,
};

/// A topiary shape to grow: its leaves, its shape, its head's width and
/// height and the bare stem under it, metres.
#[derive(Clone, Copy)]
pub(in crate::app) struct Cut {
    pub look: axcenity_procedural::hedge::HedgeLook,
    pub shape: axcenity_procedural::hedge::Topiary,
    pub width: f32,
    pub height: f32,
    pub clear: f32,
}

/// The topiary's seed: the same shape grows the same way every time.
const TOPIARY_SEED: u32 = 7;

/// Engine units in a metre.
const UNITS_PER_METRE: f32 = 1.0 / 0.35;

/// The garden plants, in the order they're listed.
pub(in crate::app) const GARDEN_PLANTS: [GardenPlant; 15] = [
    GardenPlant {
        id: "garden:Lavender",
        model: "assets/plants/Lavender.glb",
        name: tr_key("Lavender"),
        about: tr_key(
            "A rounded grey-green mound with violet flower spikes, for a bed's edge or \
                along a path. Evergreen.",
        ),
        section: tr_key("Garden plants"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:Hosta",
        model: "assets/plants/Hosta.glb",
        name: tr_key("Hosta"),
        about: tr_key(
            "A low clump of big, ribbed, heart-shaped leaves with lilac flower stalks, \
                for a shady bed. Dies back in autumn.",
        ),
        section: tr_key("Garden plants"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:HostaVariegated",
        model: "assets/plants/HostaVariegated.glb",
        name: tr_key("Hosta, cream-edged"),
        about: tr_key("A hosta whose leaves are edged in cream."),
        section: tr_key("Garden plants"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:FountainGrass",
        model: "assets/plants/FountainGrass.glb",
        name: tr_key("Fountain grass"),
        about: tr_key(
            "An ornamental grass: fine blades arching over into a fountain, with buff \
                bottlebrush plumes. Turns straw in autumn.",
        ),
        section: tr_key("Garden plants"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:BoxBallSmall",
        model: "assets/hedges/BoxBallSmall.glb",
        name: tr_key("Box ball, small"),
        about: tr_key("A clipped box ball 40 cm across, for a pot or the front of a bed."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Ball,
            width: 0.4,
            height: 0.38,
            clear: 0.0,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:BoxBall",
        model: "assets/hedges/BoxBall.glb",
        name: tr_key("Box ball"),
        about: tr_key("A clipped box ball 70 cm across, by a door or along a path."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Ball,
            width: 0.7,
            height: 0.66,
            clear: 0.0,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:BoxCone",
        model: "assets/hedges/BoxCone.glb",
        name: tr_key("Box cone"),
        about: tr_key("A clipped box cone 1.2 m high, in pairs by a door or gate."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Cone,
            width: 0.55,
            height: 1.2,
            clear: 0.0,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:BoxSpiral",
        model: "assets/hedges/BoxSpiral.glb",
        name: tr_key("Box spiral"),
        about: tr_key("A box cone clipped into a spiral up its bare stem, 1.5 m high."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Spiral { turns: 5.5 },
            width: 0.6,
            height: 1.5,
            clear: 0.0,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:YewCone",
        model: "assets/hedges/YewCone.glb",
        name: tr_key("Yew cone"),
        about: tr_key("A tall clipped yew cone, 2 m high, dark green all year."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Yew,
            shape: Topiary::Cone,
            width: 0.9,
            height: 2.0,
            clear: 0.0,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:BoxStandard",
        model: "assets/hedges/BoxStandard.glb",
        name: tr_key("Box lollipop"),
        about: tr_key("A clipped box ball on a bare stem 80 cm high, for a pot by a door."),
        section: tr_key("Topiary"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Ball,
            width: 0.45,
            height: 0.43,
            clear: 0.8,
        }),
        pot: None,
    },
    GardenPlant {
        id: "garden:TerracottaPot",
        model: "assets/plants/TerracottaPot.glb",
        name: tr_key("Terracotta pot"),
        about: tr_key("A plain clay pot 34 cm across, filled with soil."),
        section: tr_key("Pots"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:SquarePlanter",
        model: "assets/plants/SquarePlanter.glb",
        name: tr_key("Square planter"),
        about: tr_key("A tapered grey planter 40 cm square, filled with soil."),
        section: tr_key("Pots"),
        cut: None,
        pot: None,
    },
    GardenPlant {
        id: "garden:GeraniumPot",
        model: "assets/plants/Geranium.glb",
        name: tr_key("Geraniums in a pot"),
        about: tr_key("Scarlet zonal geraniums in a terracotta pot, for a step or a sill."),
        section: tr_key("Pots"),
        cut: None,
        pot: Some(TERRACOTTA),
    },
    GardenPlant {
        id: "garden:BoxBallPot",
        model: "assets/hedges/BoxBallPotted.glb",
        name: tr_key("Box ball in a pot"),
        about: tr_key("A clipped box ball in a terracotta pot."),
        section: tr_key("Pots"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Ball,
            width: 0.36,
            height: 0.34,
            clear: 0.0,
        }),
        pot: Some(TERRACOTTA),
    },
    GardenPlant {
        id: "garden:BoxStandardPlanter",
        model: "assets/hedges/BoxStandardPotted.glb",
        name: tr_key("Box lollipop in a planter"),
        about: tr_key("A box ball on a bare stem in a square planter, in pairs by a door."),
        section: tr_key("Pots"),
        cut: Some(Cut {
            look: HedgeLook::Boxwood,
            shape: Topiary::Ball,
            width: 0.42,
            height: 0.4,
            clear: 0.6,
        }),
        pot: Some(PLANTER),
    },
];

/// The garden plant a tile's id (or a picture's path) names.
pub(in crate::app) fn garden_plant_of(piece: &str) -> Option<&'static GardenPlant> {
    GARDEN_PLANTS.iter().find(|plant| plant.id == piece)
}

/// The model file of the garden plant `piece` names, as the editor holds
/// it (`None` for a topiary, which is grown: [`garden_plant_model`]).
fn garden_plant_bytes(piece: &str) -> Option<&'static [u8]> {
    let plant = garden_plant_of(piece)?;
    super::terrain::plants::built_in_plant(plant.model).map(|(_, bytes)| bytes)
}

/// What a garden plant's picture is drawn from, for its cache's key: its
/// model file's bytes, or for a topiary what it's grown from.
pub(crate) fn garden_plant_key(piece: &str) -> Option<String> {
    let plant = garden_plant_of(piece)?;
    let hash = |entry: &str| {
        super::terrain::plants::built_in_plant(entry)
            .map(|(_, bytes)| format!("{:016x}", super::roads::fnv1a(bytes)))
    };
    let own = match plant.cut {
        Some(cut) => format!(
            "{:?} {:?} {} {} {} {TOPIARY_SEED} {}",
            cut.look,
            cut.shape,
            cut.width,
            cut.height,
            cut.clear,
            axcenity_procedural::hedge::HEDGE_GENERATOR_VERSION
        ),
        None => hash(plant.model)?,
    };
    Some(match plant.pot {
        Some(pot) => format!("{own} in {}", hash(pot.model)?),
        None => own,
    })
}

/// A topiary grown, its foot's middle at the origin.
fn grow_topiary(cut: Cut) -> axcenity_procedural::hedge::Hedge {
    let recipe = axcenity_procedural::hedge::HedgeRecipe {
        look: cut.look,
        seed: TOPIARY_SEED,
        ..Default::default()
    };
    let m = UNITS_PER_METRE;
    let size = axcenity_render::glam::Vec3::new(cut.width * m, cut.height * m, cut.width * m);
    axcenity_procedural::hedge::topiary(&recipe, cut.shape, size, cut.clear * m)
}

/// The garden plant `piece` names: read from the copy the editor holds
/// (`terrain/plants.rs`), its maps and all, or a topiary grown with the
/// hedges' maps, for its picture and its ghost.
pub(crate) fn garden_plant_model(piece: &str) -> Result<axcenity_assets::Model, String> {
    let plant =
        garden_plant_of(piece).ok_or_else(|| format!("There's no garden plant {piece}."))?;
    if let Some(cut) = plant.cut {
        let grown = grow_topiary(cut);
        let piece = grown.pieces.first().ok_or("The topiary grew nothing.")?;
        let materials = axcenity_procedural::hedge::textured(cut.look);
        return axcenity_assets::Model::from_objects(
            piece.objects_with(materials, axcenity_render::glam::Vec3::ZERO),
        )
        .map_err(|err| err.to_string());
    }
    let bytes =
        garden_plant_bytes(piece).ok_or_else(|| format!("There's no garden plant {piece}."))?;
    axcenity_assets::load_model(
        bytes,
        std::path::Path::new(""),
        axcenity_assets::ModelFormat::Gltf,
    )
    .map_err(|err| err.to_string())
}

/// Grows the topiary `plant` into the project at `project` (its hedge
/// folder, with the hedges' maps), unless it's there already.
fn write_topiary(project: &std::path::Path, plant: &GardenPlant, cut: Cut) -> Result<(), String> {
    let file = project.join(plant.model);
    if file.exists() {
        return Ok(());
    }
    let folder = file.parent().ok_or("no folder")?;
    super::hedge::write_textures(folder)?;
    let grown = grow_topiary(cut);
    let piece = grown.pieces.first().ok_or("The topiary grew nothing.")?;
    let glb = axcenity_mesh_edit::write_objects_glb(
        &piece.objects(cut.look, axcenity_render::glam::Vec3::ZERO),
        &super::hedge::hedge_maps(cut.look),
    );
    std::fs::write(&file, glb).map_err(|e| e.to_string())
}

/// A garden plant's name as its instance is named: its English name's
/// words run together, each capitalised (`Box ball, small` is
/// `BoxBallSmall`).
fn instance_name(name: &str) -> String {
    name.split([' ', ',', '-'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect()
}

/// One part of a garden plant as it stands (a potted one has two: its
/// pot, then the plant): its model in a project, its name, its model's
/// size and where its middle is from its foot, and how high its foot
/// stands (units).
#[derive(Clone)]
pub(crate) struct Standing {
    pub mesh: &'static str,
    pub name: &'static str,
    pub size: [f32; 3],
    pub center: [f32; 3],
    pub lift: f32,
}

/// One of the editor's own models (`terrain/plants.rs`), read.
fn built_in_model(entry: &str) -> Result<axcenity_assets::Model, String> {
    let (_, bytes) = super::terrain::plants::built_in_plant(entry)
        .ok_or_else(|| format!("The editor has no model {entry}."))?;
    axcenity_assets::load_model(
        bytes,
        std::path::Path::new(""),
        axcenity_assets::ModelFormat::Gltf,
    )
    .map_err(|err| err.to_string())
}

/// The parts of the garden plant `piece` names, with their models (read
/// or grown): for its picture and its ghost, and (their boxes) placing it.
pub(crate) fn garden_plant_parts(
    piece: &str,
) -> Result<Vec<(Standing, axcenity_assets::Model)>, String> {
    let plant =
        garden_plant_of(piece).ok_or_else(|| format!("There's no garden plant {piece}."))?;
    let mut parts = Vec::new();
    let stand = |mesh, name, model: &axcenity_assets::Model, lift| Standing {
        mesh,
        name,
        size: model.size,
        center: model.center,
        lift,
    };
    if let Some(pot) = plant.pot {
        let model = built_in_model(pot.model)?;
        parts.push((stand(pot.model, "Pot", &model, 0.0), model));
    }
    let model = garden_plant_model(piece)?;
    let lift = plant.pot.map_or(0.0, |pot| pot.soil * UNITS_PER_METRE);
    parts.push((stand(plant.model, "Plant", &model, lift), model));
    Ok(parts)
}

/// How high each of the parts of the garden plant `piece` names stands
/// (units; none when there's no such plant).
pub(in crate::app) fn garden_plant_lifts(piece: &str) -> Vec<f32> {
    garden_plant_of(piece)
        .and_then(garden_plant_boxes)
        .map(|parts| parts.iter().map(|part| part.lift).collect())
        .unwrap_or_default()
}

/// A garden plant's parts' boxes (worked out once).
fn garden_plant_boxes(plant: &GardenPlant) -> Option<Vec<Standing>> {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    static BOXES: Mutex<BTreeMap<&'static str, Vec<Standing>>> = Mutex::new(BTreeMap::new());
    let mut boxes = BOXES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = boxes.get(plant.id) {
        return Some(found.clone());
    }
    let parts: Vec<Standing> = garden_plant_parts(plant.id)
        .ok()?
        .into_iter()
        .map(|(standing, _)| standing)
        .collect();
    boxes.insert(plant.id, parts.clone());
    Some(parts)
}

/// Each species the group lists: its id in the panel (`tree:Oak`) and
/// its species. The ids are made once (a `&'static str` each, as every
/// tile's id is).
pub(in crate::app) fn species() -> &'static [(&'static str, Preset)] {
    static SPECIES: OnceLock<Vec<(&'static str, Preset)>> = OnceLock::new();
    SPECIES.get_or_init(|| {
        Preset::ALL
            .into_iter()
            .map(|preset| {
                let id: &'static str =
                    Box::leak(format!("{TREE}{}", preset.file_stem()).into_boxed_str());
                (id, preset)
            })
            .collect()
    })
}

/// The species a Plants tile's id names.
pub(in crate::app) fn species_of(piece: &str) -> Option<Preset> {
    species()
        .iter()
        .find(|(id, _)| *id == piece)
        .map(|(_, preset)| *preset)
}

/// The section a species is listed under.
pub(in crate::app) fn section_of(preset: Preset) -> &'static str {
    match preset {
        Preset::Bush
        | Preset::Boxwood
        | Preset::Juniper
        | Preset::PineSapling
        | Preset::Bramble
        | Preset::BerryShrub
        | Preset::SeaGrape
        | Preset::Banksia => tr_key("Shrubs"),
        Preset::CoconutPalm | Preset::FanPalm | Preset::TreeFern | Preset::JoshuaTree => {
            tr_key("Palms and desert")
        }
        _ => tr_key("Trees"),
    }
}

/// About how tall `preset` stands once placed, in units: its recipe's
/// height (`TreeRecipe::height`, its trunk's length; limbs reach a little
/// higher or lower). The project's own recipe when it has one, as that is
/// what's grown (it may have been made shorter in Tree Studio), else the
/// built-in one.
pub(in crate::app) fn tree_height(project: Option<&std::path::Path>, preset: Preset) -> f32 {
    project
        .and_then(|project| std::fs::read_to_string(recipe_path(project, preset)).ok())
        .and_then(|text| TreeRecipe::from_json(&text).ok())
        .unwrap_or_else(|| TreeRecipe::preset(preset))
        .height()
}

/// Where `project` keeps `preset`'s recipe.
fn recipe_path(project: &std::path::Path, preset: Preset) -> std::path::PathBuf {
    project
        .join(crate::tree_studio::TREES_FOLDER)
        .join(format!("{}.axtree", preset.file_stem()))
}

/// A tree's height on its Plants tile: in metres while lengths show in
/// units (a beginner knows how tall 23 m is, not 66 units), to a tenth
/// under 10 m, else whole.
pub(in crate::app) fn height_label(units: f32) -> String {
    use axcenity_core::units::{LengthUnit, format_length};
    let unit = match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => LengthUnit::Metres,
        unit => unit,
    };
    let per = unit.in_units();
    let shown = f64::from(units) / per;
    let step = if shown < 10.0 { 0.1 } else { 1.0 };
    format_length(((shown / step).round() * step).max(step) * per, unit)
}

/// The heights of the species shown, kept until their recipe in the
/// project changes (looked at again each time a tile is drawn: one file
/// time each).
#[derive(Default)]
pub(in crate::app) struct TreeHeights {
    known: std::collections::HashMap<Preset, (Option<std::time::SystemTime>, f32)>,
}

impl TreeHeights {
    /// [`tree_height`], read again only when the project's recipe of it
    /// was written since.
    pub(in crate::app) fn of(&mut self, project: Option<&std::path::Path>, preset: Preset) -> f32 {
        let written = project.and_then(|project| {
            std::fs::metadata(recipe_path(project, preset))
                .and_then(|m| m.modified())
                .ok()
        });
        match self.known.get(&preset) {
            Some(&(was, height)) if was == written => height,
            _ => {
                let height = tree_height(project, preset);
                self.known.insert(preset, (written, height));
                height
            }
        }
    }
}

/// Whether `id` is a tree grown in Tree Studio (a MeshPart of a model in
/// the project's trees folder): the armed piece's ground is found through
/// its crown.
pub(in crate::app) fn is_tree(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .and_then(|instance| instance.property("MeshId"))
        .and_then(Value::as_str)
        .is_some_and(crate::tree_studio::is_tree_model)
}

impl EditorApp {
    /// The garden plant `plant` standing on `foot`, turned `yaw` degrees
    /// about the vertical, an anchored MeshPart of its model (written into
    /// the project the first time), one undo step, selected. False when it
    /// isn't (in Play, no project, file not written: the Console says why).
    pub(in crate::app) fn put_garden_plant(
        &mut self,
        plant: &GardenPlant,
        foot: DVec3,
        yaw: f64,
    ) -> bool {
        if self.playing() {
            return false;
        }
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A plant's model is written into the project: save the project first, then \
                 place the plant again.",
            );
            return false;
        };
        let mut written = match plant.cut {
            Some(cut) => write_topiary(&project, plant, cut),
            None => super::terrain::plants::write_plant(&project, plant.model)
                .map(|_| ())
                .map_err(|err| err.to_string()),
        };
        if let Some(pot) = plant.pot {
            written = written.and_then(|()| {
                super::terrain::plants::write_plant(&project, pot.model)
                    .map(|_| ())
                    .map_err(|err| err.to_string())
            });
        }
        if let Err(err) = written {
            self.output.error(format!(
                "Could not write the plant `{}`: {err}",
                plant.model
            ));
            return false;
        }
        let Some(parts) = garden_plant_boxes(plant) else {
            self.output
                .error(format!("Could not read the plant `{}`.", plant.model));
            return false;
        };
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        let (sin, cos) = yaw.to_radians().sin_cos();
        let properties = |part: &Standing| {
            // Its model is drawn centred in its box: the box's middle,
            // turned with it, from the foot.
            let [cx, cy, cz] = part.center.map(f64::from);
            let middle = DVec3::new(
                foot.x + cx * cos + cz * sin,
                foot.y + cy + f64::from(part.lift),
                foot.z - cx * sin + cz * cos,
            );
            let [x, y, z] = part.size;
            vec![
                ("MeshId", Value::String(part.mesh.to_owned())),
                ("Size", Value::Vector3(Vector3::new(x, y, z))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                (
                    "Position",
                    Value::Vector3(Vector3::new(tidy(middle.x), tidy(middle.y), tidy(middle.z))),
                ),
                (
                    "Orientation",
                    Value::Vector3(Vector3::new(0.0, tidy(yaw.rem_euclid(360.0)), 0.0)),
                ),
            ]
        };
        let name = instance_name(plant.name);
        if let [part] = parts.as_slice() {
            self.insert_named(Insertable::MeshPart, None, &name, properties(part));
            return true;
        }
        // Potted: a Model of the pot and the plant in it, so they move
        // together.
        let Ok(group) = self.world.create(ClassName::Model) else {
            return false;
        };
        for part in &parts {
            let Ok(id) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            for (property, value) in properties(part) {
                let _ = self.world.set_property(id, property, value);
            }
            let _ = self.world.set_name(id, part.name);
            let _ = self.world.set_parent(id, Some(group));
        }
        let parent = tree::insert_parent(&self.world, None, Insertable::MeshPart);
        let name = tree::unique_name(&self.world, parent, &name);
        let _ = self.world.set_name(group, &name);
        let index = self.world.get(parent).map_or(0, |p| p.children().len());
        if self.place(
            group,
            Some(Place { parent, index }),
            format!("Insert {name}"),
        ) {
            self.select_from_viewport(Some(group));
        }
        true
    }

    /// A `species` tree standing on `foot`, turned `yaw` degrees about the
    /// vertical: its model grown into the project the first time (as
    /// Insert ▸ Nature's), one undo step, selected. False when it isn't
    /// (in Play, no project, files not written: the Console says why).
    pub(in crate::app) fn put_tree(&mut self, species: Preset, foot: DVec3, yaw: f64) -> bool {
        if self.playing() {
            return false;
        }
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A tree's model is written into the project: save the project first, then \
                 place the tree again.",
            );
            return false;
        };
        let files = match tree_files(&project, species) {
            Ok(files) => files,
            Err(err) => {
                self.output
                    .error(format!("Could not write the tree's files: {err}"));
                return false;
            }
        };
        if files.grown {
            self.output.info(format!(
                "Grew `{}` from its recipe beside it. Select the tree and press Edit in Tree \
                 Studio to change its size, branches, bark and leaves.",
                files.mesh_id
            ));
        }
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        let properties = vec![
            ("MeshId", Value::String(files.mesh_id)),
            ("Size", Value::Vector3(files.size)),
            ("Anchored", Value::Bool(true)),
            (
                "Position",
                Value::Vector3(Vector3::new(
                    tidy(foot.x),
                    tidy(foot.y + f64::from(files.size.y) / 2.0),
                    tidy(foot.z),
                )),
            ),
            (
                "Orientation",
                Value::Vector3(Vector3::new(0.0, tidy(yaw.rem_euclid(360.0)), 0.0)),
            ),
        ];
        self.insert_named(Insertable::Tree, None, species.name(), properties);
        true
    }
}
