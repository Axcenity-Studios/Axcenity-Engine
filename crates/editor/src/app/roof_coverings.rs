//! Roof coverings in the editor (Paul's roofing sheet): the Floor Plan
//! panel's Covering menu on a roof, with a picture of each covering; and
//! the coverings' maps, built in (`assets/roofing/`), written into the
//! project with a material file the first time one is used
//! (`built_in_materials.rs`). The coverings themselves are the procedural
//! crate's `floor_plan::RoofCovering` (`roofing.rs`).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axcenity_core::{EnumItem, Value};
use axcenity_procedural::floor_plan::RoofCovering;

use super::built_in_materials::{self, BuiltInMaterial};
use super::*;
use crate::widgets::Tip;

/// Each covering's three maps, by its stem.
macro_rules! covering_maps {
    ($($stem:literal),*) => {
        [$(
            ($stem, [
                include_bytes!(concat!("../../../../assets/roofing/", $stem, "_color.jpg")).as_slice(),
                include_bytes!(concat!("../../../../assets/roofing/", $stem, "_normal.jpg")).as_slice(),
                include_bytes!(concat!("../../../../assets/roofing/", $stem, "_rough_ao.jpg")).as_slice(),
            ]),
        )*]
    };
}

const COVERING_MAPS: [(&str, [&[u8]; 3]); 10] = covering_maps!(
    "asphalt_shingles",
    "clay_tiles",
    "concrete_tiles",
    "slate",
    "synthetic_slate",
    "standing_seam",
    "corrugated",
    "cedar_shakes",
    "copper",
    "gravel"
);

/// `covering` as a built-in material, or `None` for Plain.
pub(crate) fn built_in(covering: RoofCovering) -> Option<BuiltInMaterial> {
    let stem = covering.stem()?;
    let (_, [color, normal, rough_ao]) = COVERING_MAPS.iter().find(|(s, _)| *s == stem)?;
    let [color_file, normal_file, rough_ao_file] = covering.maps()?;
    Some(BuiltInMaterial {
        material_file: covering.material_file()?,
        color: (color_file, color),
        normal: (normal_file, normal),
        rough_ao_metal: (rough_ao_file, rough_ao),
        normal_strength: 1.0,
        tint: [1.0; 3],
    })
}

/// What the menu calls `covering`, and its hover.
pub(super) fn words(covering: RoofCovering) -> (&'static str, &'static str) {
    match covering {
        RoofCovering::Plain => (
            "Plain",
            "The roof's own Material and Material File, in its Color.",
        ),
        RoofCovering::AsphaltShingles => (
            "Asphalt Shingles",
            "Three-tab and laminated shingles with granules, capped with cut shingles.",
        ),
        RoofCovering::ClayTiles => (
            "Clay Tiles",
            "Spanish S barrel tiles, their curves showing at the eaves, with round ridge tiles.",
        ),
        RoofCovering::ConcreteTiles => (
            "Concrete Tiles",
            "Flat interlocking concrete tiles with round ridge tiles.",
        ),
        RoofCovering::Slate => (
            "Natural Slate",
            "Split slates in courses, each a little different, with slate ridges.",
        ),
        RoofCovering::SyntheticSlate => (
            "Synthetic Slate",
            "Molded composite slates: even sizes and straight edges.",
        ),
        RoofCovering::StandingSeam => (
            "Standing Seam",
            "Metal panels with raised seams running down the slope, and a bent ridge cap.",
        ),
        RoofCovering::Corrugated => (
            "Corrugated Metal",
            "Galvanized wavy sheets, their waves showing at the eaves, with a rolled ridge.",
        ),
        RoofCovering::CedarShakes => (
            "Cedar Shakes",
            "Split cedar shakes with a rough grain, in uneven courses.",
        ),
        RoofCovering::Copper => (
            "Aged Copper",
            "Copper standing seam gone green, with brown where the patina is thin.",
        ),
        RoofCovering::Gravel => ("Gravel", "Loose gravel over a flat roof."),
    }
}

/// A small picture of each covering, in its usual colour, made once.
pub(super) fn thumbnail(
    ctx: &egui::Context,
    covering: RoofCovering,
) -> Option<egui::TextureHandle> {
    static THUMBS: OnceLock<Mutex<HashMap<RoofCovering, Option<egui::TextureHandle>>>> =
        OnceLock::new();
    let thumbs = THUMBS.get_or_init(Default::default);
    let mut thumbs = thumbs.lock().unwrap_or_else(|p| p.into_inner());
    thumbs
        .entry(covering)
        .or_insert_with(|| {
            let material = built_in(covering)?;
            let image = image::load_from_memory(material.color.1).ok()?;
            // A third of a map: about a metre of the covering, a few
            // courses.
            let crop = image.crop_imm(0, 0, image.width() / 3, image.height() / 3);
            let mut small = crop
                .resize_exact(48, 48, image::imageops::FilterType::Triangle)
                .to_rgba8();
            // The maps are grey around 0.81 (sRGB): tinted as the roof is.
            let tint = covering.color();
            for pixel in small.pixels_mut() {
                for (c, t) in pixel.0.iter_mut().zip([tint.r, tint.g, tint.b]) {
                    *c = (f32::from(*c) * t / 0.81).clamp(0.0, 255.0) as u8;
                }
            }
            let picture = egui::ColorImage::from_rgba_unmultiplied([48, 48], small.as_raw());
            Some(ctx.load_texture(
                format!("roof-covering-{}", covering.name()),
                picture,
                egui::TextureOptions::LINEAR,
            ))
        })
        .clone()
}

/// The coverings the Covering row shows before More: the ones most roofs
/// have.
const EVERYDAY: [RoofCovering; 5] = [
    RoofCovering::AsphaltShingles,
    RoofCovering::StandingSeam,
    RoofCovering::Slate,
    RoofCovering::ClayTiles,
    RoofCovering::CedarShakes,
];

/// The Covering row for a roof covered with `current`: picture tiles of
/// the everyday coverings (and `current`, if it isn't one), More opening
/// every other one under them. Gives the one picked.
pub(super) fn covering_menu(ui: &mut egui::Ui, current: RoofCovering) -> Option<RoofCovering> {
    use super::quick_tiles::{self, Clicked};
    const SALT: &str = "roof covering";
    ui.label("Covering").tip("What covers the roof: shingles, tiles, slate, metal, shakes or gravel. Picking one sets the roof's Color to its usual color; change Color afterwards to tint it.");
    let ctx = ui.ctx().clone();
    let open = quick_tiles::is_open(&ctx, SALT);
    let shown = quick_tiles::first_then(EVERYDAY.to_vec(), vec![current]);
    let tile = |covering| quick_tiles::covering_tile(&ctx, covering, covering);
    let tiles: Vec<_> = shown.iter().copied().map(tile).collect();
    let mut picked = None;
    match quick_tiles::tile_row(ui, &tiles, Some(&current), Some(open)) {
        Some(Clicked::Pick(covering)) => picked = Some(covering),
        Some(Clicked::More) => quick_tiles::set_open(&ctx, SALT, !open),
        None => {}
    }
    if open {
        let rest: Vec<_> = RoofCovering::ALL
            .into_iter()
            .filter(|covering| !shown.contains(covering))
            .map(tile)
            .collect();
        if let Some(Clicked::Pick(covering)) =
            quick_tiles::tile_row(ui, &rest, Some(&current), None)
        {
            picked = Some(covering);
        }
    }
    picked
}

/// A new roof's pitch in degrees: 9 in 12, as most siding houses' roofs
/// are, steeper than the class's 30° (the whole-house pass, 2026-12-30;
/// at 30° a two-storey house's roof hid behind its eaves from the
/// sidewalk). Saved roofs keep theirs.
pub(super) const NEW_ROOF_PITCH: f64 = 36.87;

/// A new roof's covering: dark asphalt shingles whose courses show, the
/// commonest roof on a house with siding. Saved roofs keep theirs.
pub(super) const NEW_ROOF_COVERING: RoofCovering = RoofCovering::AsphaltShingles;

impl EditorApp {
    /// A new roof's settings, after the class's: [`NEW_ROOF_PITCH`] and
    /// [`NEW_ROOF_COVERING`] in its usual colour, the covering's files
    /// written into the project first.
    pub(super) fn new_roof_properties(&mut self) -> Vec<(&'static str, Value)> {
        self.install_roof_covering(NEW_ROOF_COVERING);
        vec![
            ("Pitch", Value::Number(NEW_ROOF_PITCH)),
            (
                "Covering",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanRoofCovering".to_owned(),
                    item: NEW_ROOF_COVERING.name().to_owned(),
                }),
            ),
            ("Color", Value::Color3(NEW_ROOF_COVERING.color())),
        ]
    }

    /// Covers `roof` with `covering` and gives it the covering's usual
    /// colour, as one step, writing the covering's files into the project
    /// first.
    pub(super) fn change_roof_covering(&mut self, roof: InstanceId, covering: RoofCovering) {
        self.install_roof_covering(covering);
        let who = self
            .world
            .get(roof)
            .map_or(String::new(), |i| i.name().to_owned());
        let value = Value::EnumItem(EnumItem {
            enum_name: "PlanRoofCovering".to_owned(),
            item: covering.name().to_owned(),
        });
        let mut edits = vec![Edit::Property("Covering", value)];
        if covering != RoofCovering::Plain {
            edits.push(Edit::Property("Color", Value::Color3(covering.color())));
        }
        let (label, _) = words(covering);
        self.change_many(
            Field::Property("Covering"),
            format!("Cover {who} in {label}"),
            vec![(roof, edits)],
        );
        self.generate_frame();
    }

    /// Writes `covering`'s maps and material file into the open project if
    /// they aren't there, and has them read afresh.
    pub(super) fn install_roof_covering(&mut self, covering: RoofCovering) {
        let (Some(folder), Some(material)) = (self.roof_project_folder(), built_in(covering))
        else {
            return;
        };
        match built_in_materials::install(&folder, &material) {
            Ok(true) => {
                for path in material.paths() {
                    self.assets.forget(path);
                }
                self.asset_browser.refresh();
            }
            Ok(false) => {}
            Err(err) => self.output.error(format!(
                "Could not add the {} covering to the project: {err}",
                words(covering).0
            )),
        }
    }

    /// Writes into the project the files of any covering a roof uses that
    /// isn't there yet (set by a script or Properties, pasted, or from an
    /// older copy of the project), at most once a second.
    pub(super) fn install_used_roof_coverings(&mut self) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let Some(folder) = self.roof_project_folder() else {
            return;
        };
        let mut used = HashSet::new();
        for id in self.world.descendants_iter(self.world.root()) {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            if instance.class() == ClassName::PlanRoof {
                let covering = RoofCovering::of(instance.property("Covering"));
                if covering.stem().is_some() {
                    used.insert(covering);
                }
            }
        }
        for covering in used {
            let missing = covering
                .material_file()
                .is_some_and(|file| !folder.join(file).exists());
            if missing {
                self.install_roof_covering(covering);
            }
        }
    }

    fn roof_project_folder(&self) -> Option<PathBuf> {
        self.project.as_ref().map(|project| project.folder.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_covering_but_plain_has_its_maps_built_in() {
        for covering in RoofCovering::ALL {
            let material = built_in(covering);
            assert_eq!(
                material.is_some(),
                covering != RoofCovering::Plain,
                "{covering:?}"
            );
            if let Some(material) = material {
                for (_, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                    assert!(image::load_from_memory(bytes).is_ok(), "{covering:?}");
                }
            }
        }
    }
}
