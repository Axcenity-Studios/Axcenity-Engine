//! The roadside hardware's materials (galvanized steel, the same
//! weathered, precast concrete, worn moulded plastic, and the storm
//! drains' cast iron, the same grimy and worn:
//! `procedural::road_props::GALVANIZED_MATERIAL`, the same dulled for a
//! gabion's mesh (`DULL_GALVANIZED_MATERIAL`), `WEATHERED_MATERIAL`,
//! `PRECAST_CONCRETE_MATERIAL`, a noise wall's `NOISE_WALL_MATERIAL`,
//! `ORANGE_PLASTIC_MATERIAL` and
//! `WHITE_PLASTIC_MATERIAL` (one set of maps in two colours),
//! `CAST_IRON_MATERIAL`, `GRIMY_CAST_IRON_MATERIAL` (its maps, darker)
//! and `WORN_CAST_IRON_MATERIAL`): their maps are built in
//! (`assets/roads/hardware/`)
//! and written into the project, with a material file, the first time a
//! road's guardrail (or another kit's piece) uses one
//! ([`project_materials`](super::project_materials)).

use axcenity_procedural::road_props::{
    CAST_IRON_MATERIAL, DULL_GALVANIZED_MATERIAL, GALVANIZED_MATERIAL, GRIMY_CAST_IRON_MATERIAL,
    NOISE_WALL_MATERIAL, ORANGE_PLASTIC_MATERIAL, PLASTIC_ORANGE, PLASTIC_WHITE,
    PRECAST_CONCRETE_MATERIAL, WEATHERED_MATERIAL, WHITE_PLASTIC_MATERIAL, WORN_CAST_IRON_MATERIAL,
};

use super::built_in_materials::BuiltInMaterial;

/// Each material's stem (its maps' names), its material file, and its
/// colour over the maps.
const MATERIALS: [(&str, &str, [f32; 3]); 10] = [
    ("galvanized", GALVANIZED_MATERIAL, [1.0; 3]),
    // A gabion's mesh: the same zinc, dull and darker.
    ("galvanized", DULL_GALVANIZED_MATERIAL, [0.55; 3]),
    ("galvanized_weathered", WEATHERED_MATERIAL, [1.0; 3]),
    ("precast_concrete", PRECAST_CONCRETE_MATERIAL, [1.0; 3]),
    ("noise_wall_concrete", NOISE_WALL_MATERIAL, [1.0; 3]),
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
    ("cast_iron", CAST_IRON_MATERIAL, [1.0; 3]),
    // In the shade of a grate's slots: the same iron, darker.
    ("cast_iron", GRIMY_CAST_IRON_MATERIAL, [0.5; 3]),
    ("cast_iron_worn", WORN_CAST_IRON_MATERIAL, [1.0; 3]),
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
        "noise_wall_concrete" => of!("noise_wall_concrete"),
        "moulded_plastic" => of!("moulded_plastic"),
        "cast_iron" => of!("cast_iron"),
        "cast_iron_worn" => of!("cast_iron_worn"),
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
            NOISE_WALL_MATERIAL,
            ORANGE_PLASTIC_MATERIAL,
            WHITE_PLASTIC_MATERIAL,
            CAST_IRON_MATERIAL,
            GRIMY_CAST_IRON_MATERIAL,
            WORN_CAST_IRON_MATERIAL,
        ] {
            let material = built_in(file).unwrap();
            for (_, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                assert!(image::load_from_memory(bytes).is_ok(), "{file}");
            }
        }
    }
}
