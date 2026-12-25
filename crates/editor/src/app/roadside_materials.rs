//! The roadside hardware's materials (galvanized steel, the same
//! weathered, precast concrete and worn moulded plastic:
//! `procedural::road_props::GALVANIZED_MATERIAL`, the same dulled for a
//! gabion's mesh (`DULL_GALVANIZED_MATERIAL`), `WEATHERED_MATERIAL`,
//! `PRECAST_CONCRETE_MATERIAL`, and `ORANGE_PLASTIC_MATERIAL` and `WHITE_PLASTIC_MATERIAL`, one set of maps in two colours): their maps are built in (`assets/roads/hardware/`)
//! and written into the project, with a material file, the first time a
//! road's guardrail (or another kit's piece) uses one.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axcenity_core::{ClassName, Value};
use axcenity_procedural::road_props::{
    DULL_GALVANIZED_MATERIAL, GALVANIZED_MATERIAL, ORANGE_PLASTIC_MATERIAL, PLASTIC_ORANGE,
    PLASTIC_WHITE, PRECAST_CONCRETE_MATERIAL, WEATHERED_MATERIAL, WHITE_PLASTIC_MATERIAL,
};

use super::EditorApp;
use super::built_in_materials::{self, BuiltInMaterial};

/// Each material's stem (its maps' names), its material file, and its
/// colour over the maps.
const MATERIALS: [(&str, &str, [f32; 3]); 6] = [
    ("galvanized", GALVANIZED_MATERIAL, [1.0; 3]),
    // A gabion's mesh: the same zinc, dull and darker.
    ("galvanized", DULL_GALVANIZED_MATERIAL, [0.55; 3]),
    ("galvanized_weathered", WEATHERED_MATERIAL, [1.0; 3]),
    ("precast_concrete", PRECAST_CONCRETE_MATERIAL, [1.0; 3]),
    (
        "moulded_plastic",
        ORANGE_PLASTIC_MATERIAL,
        rgb(PLASTIC_ORANGE),
    ),
    (
        "moulded_plastic",
        WHITE_PLASTIC_MATERIAL,
        rgb(PLASTIC_WHITE),
    ),
];

const fn rgb(color: axcenity_core::Color3) -> [f32; 3] {
    [color.r, color.g, color.b]
}

/// The built-in maps of the material `stem`: colour, normal, and
/// roughness, occlusion and metalness.
fn maps(stem: &str) -> Option<[&'static [u8]; 3]> {
    macro_rules! of {
        ($stem:literal) => {
            [
                include_bytes!(concat!(
                    "../../../../assets/roads/hardware/",
                    $stem,
                    "_color.jpg"
                )),
                include_bytes!(concat!(
                    "../../../../assets/roads/hardware/",
                    $stem,
                    "_normal.jpg"
                )),
                include_bytes!(concat!(
                    "../../../../assets/roads/hardware/",
                    $stem,
                    "_rough_ao.jpg"
                )),
            ]
        };
    }
    Some(match stem {
        "galvanized" => of!("galvanized"),
        "galvanized_weathered" => of!("galvanized_weathered"),
        "precast_concrete" => of!("precast_concrete"),
        "moulded_plastic" => of!("moulded_plastic"),
        _ => return None,
    })
}

/// The built-in material whose file is `file`, if it's one of these.
pub(crate) fn built_in(file: &str) -> Option<BuiltInMaterial> {
    let (stem, material_file, tint) = MATERIALS.iter().find(|(_, path, _)| *path == file)?;
    let [color, normal, rough_ao] = maps(stem)?;
    let map = |kind: &str| format!("assets/textures/roadside/{stem}_{kind}.jpg");
    Some(BuiltInMaterial {
        material_file: (*material_file).to_owned(),
        color: (map("color"), color),
        normal: (map("normal"), normal),
        rough_ao_metal: (map("rough_ao"), rough_ao),
        normal_strength: 1.0,
        tint: *tint,
    })
}

impl EditorApp {
    /// Writes into the project the files of any roadside material a
    /// road's pieces use that isn't there yet, at most once a second. Run
    /// after the generators, so a road's new guardrail finds its material
    /// on the next frame.
    pub(super) fn install_used_roadside_materials(&mut self) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let mut used = HashSet::new();
        for path in self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        }) {
            let Some(instance) = self.world.get(path) else {
                continue;
            };
            for &child in instance.children() {
                let variant = self
                    .world
                    .get(child)
                    .and_then(|part| part.property("MaterialVariant"))
                    .and_then(Value::as_str);
                if let Some(variant) = variant.filter(|v| MATERIALS.iter().any(|m| m.1 == *v)) {
                    used.insert(variant.to_owned());
                }
            }
        }
        for file in used {
            if folder.join(&file).exists() {
                continue;
            }
            let Some(material) = built_in(&file) else {
                continue;
            };
            match built_in_materials::install(&folder, &material) {
                Ok(_) => {
                    for path in material.paths() {
                        self.assets.forget(path);
                    }
                }
                Err(err) => self.output.error(format!(
                    "Could not add the roadside material {file} to the project: {err}"
                )),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_roadside_material_has_its_maps_built_in() {
        for file in [
            GALVANIZED_MATERIAL,
            DULL_GALVANIZED_MATERIAL,
            WEATHERED_MATERIAL,
            PRECAST_CONCRETE_MATERIAL,
            ORANGE_PLASTIC_MATERIAL,
            WHITE_PLASTIC_MATERIAL,
        ] {
            let material = built_in(file).unwrap();
            for (_, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                assert!(image::load_from_memory(bytes).is_ok(), "{file}");
            }
        }
    }
}
