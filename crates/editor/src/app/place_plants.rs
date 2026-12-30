//! The Place panel's Plants group (`place_browser.rs`): a tile per tree
//! species Insert ▸ Nature grows (`tree::Preset`), by kind (trees, shrubs,
//! palms and desert plants), with the Tree Studio gallery's picture of the
//! tree it starts as (`tree_studio/gallery.rs`, drawn once on a thread and
//! cached). Armed, a blueprint stand-in of its size class stands on the
//! ground under the mouse (the tree is only grown when it's placed); a
//! click grows its model into the project the first time, as Insert's
//! does, and stands the tree there ([`EditorApp::put_tree`]).
//!
//! Under Garden plants, the built-in bed perennials (`assets/plants/`,
//! drawn by its `bake.py`): lavender, hostas, fountain grass. Armed, the
//! plant itself is its ghost; a click writes its model into the project
//! the first time and stands it there ([`EditorApp::put_garden_plant`]).

use std::sync::OnceLock;

use axcenity_locale::tr_key;
use axcenity_procedural::tree::Preset;
use axcenity_render::glam::DVec3;

use super::trees::tree_files;
use super::*;

/// What a Plants tile's id starts with.
pub(in crate::app) const TREE: &str = "tree:";

/// What a Garden plants tile's id starts with (as the picture's path,
/// `asset_browser/look.rs`'s `GARDEN`).
pub(in crate::app) const GARDEN: &str = "garden:";

/// A built-in bed plant the Plants group lists under Garden plants.
pub(in crate::app) struct GardenPlant {
    /// Its tile's id (`garden:Lavender`).
    pub id: &'static str,
    /// Its model in a project.
    pub model: &'static str,
    /// Its name in English.
    pub name: &'static str,
    pub about: &'static str,
}

/// The garden plants, in the order they're listed.
pub(in crate::app) const GARDEN_PLANTS: [GardenPlant; 4] = [
    GardenPlant {
        id: "garden:Lavender",
        model: "assets/plants/Lavender.glb",
        name: tr_key("Lavender"),
        about: tr_key(
            "A rounded grey-green mound with violet flower spikes, for a bed's edge or \
                along a path. Evergreen.",
        ),
    },
    GardenPlant {
        id: "garden:Hosta",
        model: "assets/plants/Hosta.glb",
        name: tr_key("Hosta"),
        about: tr_key(
            "A low clump of big, ribbed, heart-shaped leaves with lilac flower stalks, \
                for a shady bed. Dies back in autumn.",
        ),
    },
    GardenPlant {
        id: "garden:HostaVariegated",
        model: "assets/plants/HostaVariegated.glb",
        name: tr_key("Hosta, cream-edged"),
        about: tr_key("A hosta whose leaves are edged in cream."),
    },
    GardenPlant {
        id: "garden:FountainGrass",
        model: "assets/plants/FountainGrass.glb",
        name: tr_key("Fountain grass"),
        about: tr_key(
            "An ornamental grass: fine blades arching over into a fountain, with buff \
                bottlebrush plumes. Turns straw in autumn.",
        ),
    },
];

/// The garden plant a tile's id (or a picture's path) names.
pub(in crate::app) fn garden_plant_of(piece: &str) -> Option<&'static GardenPlant> {
    GARDEN_PLANTS.iter().find(|plant| plant.id == piece)
}

/// The model file of the garden plant `piece` names, as the editor holds
/// it.
pub(crate) fn garden_plant_bytes(piece: &str) -> Option<&'static [u8]> {
    let plant = garden_plant_of(piece)?;
    super::terrain::plants::built_in_plant(plant.model).map(|(_, bytes)| bytes)
}

/// The garden plant `piece` names, read from the copy the editor holds
/// (`terrain/plants.rs`), its maps and all: for its picture and its ghost.
pub(crate) fn garden_plant_model(piece: &str) -> Result<axcenity_assets::Model, String> {
    let bytes =
        garden_plant_bytes(piece).ok_or_else(|| format!("There's no garden plant {piece}."))?;
    axcenity_assets::load_model(
        bytes,
        std::path::Path::new(""),
        axcenity_assets::ModelFormat::Gltf,
    )
    .map_err(|err| err.to_string())
}

/// A model's box: its size and where its middle is from its origin, units.
type ModelBox = ([f32; 3], [f32; 3]);

/// A garden plant's box: its size and where its middle is from its foot
/// (read once).
fn garden_plant_box(plant: &GardenPlant) -> Option<ModelBox> {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    static BOXES: Mutex<BTreeMap<&'static str, ModelBox>> = Mutex::new(BTreeMap::new());
    let mut boxes = BOXES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = boxes.get(plant.id) {
        return Some(*found);
    }
    let model = garden_plant_model(plant.id).ok()?;
    boxes.insert(plant.id, (model.size, model.center));
    Some((model.size, model.center))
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

/// How tall a species' stand-in ghost is, units: about a grown tree's or
/// a shrub's (its real size is only known once it's grown).
pub(in crate::app) fn stand_in_height(preset: Preset) -> f32 {
    if section_of(preset) == "Shrubs" {
        4.0
    } else {
        18.0
    }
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
        if let Err(err) = super::terrain::plants::write_plant(&project, plant.model) {
            self.output.error(format!(
                "Could not write the plant `{}`: {err}",
                plant.model
            ));
            return false;
        }
        let Some((size, center)) = garden_plant_box(plant) else {
            self.output
                .error(format!("Could not read the plant `{}`.", plant.model));
            return false;
        };
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        // Its model is drawn centred in its box: the box's middle, turned
        // with it, from the foot.
        let (sin, cos) = yaw.to_radians().sin_cos();
        let [cx, cy, cz] = center.map(f64::from);
        let middle = DVec3::new(
            foot.x + cx * cos + cz * sin,
            foot.y + cy,
            foot.z - cx * sin + cz * cos,
        );
        let properties = vec![
            ("MeshId", Value::String(plant.model.to_owned())),
            (
                "Size",
                Value::Vector3(Vector3::new(size[0], size[1], size[2])),
            ),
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
        ];
        self.insert_named(
            Insertable::MeshPart,
            None,
            &plant.name.replace([' ', ','], ""),
            properties,
        );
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
