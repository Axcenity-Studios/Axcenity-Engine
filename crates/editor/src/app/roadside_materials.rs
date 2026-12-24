//! The roadside hardware's materials (galvanized steel, the same
//! weathered, and precast concrete: `procedural::road_props::GALVANIZED_MATERIAL`,
//! `WEATHERED_MATERIAL` and `PRECAST_CONCRETE_MATERIAL`): their maps are built in (`assets/roads/hardware/`)
//! and written into the project, with a material file, the first time a
//! road's guardrail (or another kit's piece) uses one.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axcenity_core::{ClassName, Value};
use axcenity_procedural::road_props::{
    GALVANIZED_MATERIAL, PRECAST_CONCRETE_MATERIAL, WEATHERED_MATERIAL,
};

use super::EditorApp;
use super::built_in_materials::{self, BuiltInMaterial};

/// Each material's stem (its maps' names) and its material file.
const MATERIALS: [(&str, &str, [&[u8]; 3]); 3] = [
    (
        "galvanized",
        GALVANIZED_MATERIAL,
        [
            include_bytes!("../../../../assets/roads/hardware/galvanized_color.jpg"),
            include_bytes!("../../../../assets/roads/hardware/galvanized_normal.jpg"),
            include_bytes!("../../../../assets/roads/hardware/galvanized_rough_ao.jpg"),
        ],
    ),
    (
        "galvanized_weathered",
        WEATHERED_MATERIAL,
        [
            include_bytes!("../../../../assets/roads/hardware/galvanized_weathered_color.jpg"),
            include_bytes!("../../../../assets/roads/hardware/galvanized_weathered_normal.jpg"),
            include_bytes!("../../../../assets/roads/hardware/galvanized_weathered_rough_ao.jpg"),
        ],
    ),
    (
        "precast_concrete",
        PRECAST_CONCRETE_MATERIAL,
        [
            include_bytes!("../../../../assets/roads/hardware/precast_concrete_color.jpg"),
            include_bytes!("../../../../assets/roads/hardware/precast_concrete_normal.jpg"),
            include_bytes!("../../../../assets/roads/hardware/precast_concrete_rough_ao.jpg"),
        ],
    ),
];

/// The built-in material whose file is `file`, if it's one of these.
pub(crate) fn built_in(file: &str) -> Option<BuiltInMaterial> {
    let (stem, material_file, [color, normal, rough_ao]) =
        MATERIALS.iter().find(|(_, path, _)| *path == file)?;
    let map = |kind: &str| format!("assets/textures/roadside/{stem}_{kind}.jpg");
    Some(BuiltInMaterial {
        material_file: (*material_file).to_owned(),
        color: (map("color"), color),
        normal: (map("normal"), normal),
        rough_ao_metal: (map("rough_ao"), rough_ao),
        normal_strength: 1.0,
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
        for file in [GALVANIZED_MATERIAL, WEATHERED_MATERIAL] {
            let material = built_in(file).unwrap();
            for (_, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                assert!(image::load_from_memory(bytes).is_ok(), "{file}");
            }
        }
    }
}
