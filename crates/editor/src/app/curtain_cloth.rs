//! The cloth a floor plan window's curtains, sheers and blinds are drawn
//! in (`procedural`'s `floor_plan::CURTAIN_CLOTH`): the built-in Fabric's
//! photograph (`assets/surfaces/fabric_*`), written into the project with
//! its material file the first time a window's dressing names it
//! (`project_materials.rs`). It lets light through, so from inside by day
//! a curtain or blind glows a little in its colour.

use axcenity_assets::MaterialFile;
use axcenity_procedural::floor_plan::CURTAIN_CLOTH;

use super::built_in_materials::BuiltInMaterial;

/// How much light from behind the cloth comes through: more than the
/// awning's canvas, as curtain cloth is thinner.
const TRANSLUCENCY: f32 = 0.5;

/// The cloth as a built-in material, and its material file, when `file`
/// is its project path.
pub(crate) fn built_in(file: &str) -> Option<(BuiltInMaterial, MaterialFile)> {
    (file == CURTAIN_CLOTH).then(|| {
        let material = BuiltInMaterial {
            material_file: CURTAIN_CLOTH.to_owned(),
            color: (
                "assets/textures/finishes/curtain_cloth_color.jpg".to_owned(),
                include_bytes!("../../../../assets/surfaces/fabric_color.jpg").as_slice(),
            ),
            normal: (
                "assets/textures/finishes/curtain_cloth_normal.jpg".to_owned(),
                include_bytes!("../../../../assets/surfaces/fabric_normal.jpg").as_slice(),
            ),
            rough_ao_metal: (
                "assets/textures/finishes/curtain_cloth_rough_ao.jpg".to_owned(),
                include_bytes!("../../../../assets/surfaces/fabric_rough_ao.jpg").as_slice(),
            ),
            normal_strength: 0.6,
            tint: [1.0; 3],
        };
        let file = MaterialFile {
            tiling: Some([2.0, 2.0]),
            translucency: Some(TRANSLUCENCY),
            ..material.file()
        };
        (material, file)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curtain_cloth_lets_light_through() {
        assert!(built_in("assets/materials/finishes/Brick.material.json").is_none());
        let (material, file) = built_in(CURTAIN_CLOTH).unwrap();
        assert_eq!(material.material_file, CURTAIN_CLOTH);
        assert_eq!(file.translucency, Some(TRANSLUCENCY));
        assert!(
            material
                .paths()
                .iter()
                .all(|path| path.starts_with("assets/"))
        );
    }
}
