//! The canvas a floor plan's fabric awnings are drawn in (`procedural`'s
//! `floor_plan::AWNING_CANVAS`): its maps are built in
//! (`assets/finishes/awning_canvas_*`) and written into the project with
//! its material file the first time an awning names it
//! (`project_materials.rs`). The file repeats the maps eight times across
//! a part's `TileSize`, so the threads come out their size, and lets a
//! little light through, so an awning glows in its colour from below.

use axcenity_assets::MaterialFile;
use axcenity_procedural::floor_plan::AWNING_CANVAS;

use super::built_in_materials::BuiltInMaterial;

/// How much light from behind the canvas lets through.
const TRANSLUCENCY: f32 = 0.4;

/// The canvas as a built-in material, and its material file, when `file`
/// is its project path.
pub(crate) fn built_in(file: &str) -> Option<(BuiltInMaterial, MaterialFile)> {
    (file == AWNING_CANVAS).then(|| {
        let material = BuiltInMaterial {
            material_file: AWNING_CANVAS.to_owned(),
            color: (
                "assets/textures/finishes/awning_canvas_color.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/awning_canvas_color.jpg").as_slice(),
            ),
            normal: (
                "assets/textures/finishes/awning_canvas_normal.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/awning_canvas_normal.jpg").as_slice(),
            ),
            rough_ao_metal: (
                "assets/textures/finishes/awning_canvas_rough_ao.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/awning_canvas_rough_ao.jpg").as_slice(),
            ),
            normal_strength: 1.0,
            tint: [1.0; 3],
        };
        let file = MaterialFile {
            tiling: Some([8.0, 8.0]),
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
    fn the_awning_canvas_repeats_eight_times_and_lets_light_through() {
        assert!(built_in("assets/materials/finishes/Brick.material.json").is_none());
        let (material, file) = built_in(AWNING_CANVAS).unwrap();
        assert_eq!(material.material_file, AWNING_CANVAS);
        assert_eq!(file.tiling, Some([8.0, 8.0]));
        assert_eq!(file.translucency, Some(TRANSLUCENCY));
        assert!(
            material
                .paths()
                .iter()
                .all(|path| path.starts_with("assets/"))
        );
    }
}
