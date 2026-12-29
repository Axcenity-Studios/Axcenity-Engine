//! The Place panel's Plants group (`place_browser.rs`): a tile per tree
//! species Insert ▸ Nature grows (`tree::Preset`), by kind (trees, shrubs,
//! palms and desert plants), with the Tree Studio gallery's picture of the
//! tree it starts as (`tree_studio/gallery.rs`, drawn once on a thread and
//! cached). Armed, a blueprint stand-in of its size class stands on the
//! ground under the mouse (the tree is only grown when it's placed); a
//! click grows its model into the project the first time, as Insert's
//! does, and stands the tree there ([`EditorApp::put_tree`]).

use std::sync::OnceLock;

use axcenity_locale::tr_key;
use axcenity_procedural::tree::Preset;
use axcenity_render::glam::DVec3;

use super::trees::tree_files;
use super::*;

/// What a Plants tile's id starts with.
pub(in crate::app) const TREE: &str = "tree:";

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
            tr_key("Palms and desert plants")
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
