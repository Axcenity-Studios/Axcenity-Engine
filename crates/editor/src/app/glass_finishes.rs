//! The glass a floor plan's leaded and stained lights are drawn in
//! (`procedural`'s `floor_plan::LEADED_GLASS` and `STAINED_GLASS`): rolled
//! cathedral glass, its maps built in (`assets/finishes/cathedral_glass_*`:
//! soft streaks and clouding, a gentle ripple) and written into the
//! project with its material file the first time a light names one
//! (`project_materials.rs`). Clear quarries are as see-through as plain
//! glass; coloured pieces let the light behind them through in their
//! colour (thin cloth's lighting, `docs/rendering/models.md`), so a
//! stained window glows from inside.

use axcenity_assets::MaterialFile;
use axcenity_procedural::floor_plan::{LEADED_GLASS, STAINED_GLASS};

use super::built_in_materials::BuiltInMaterial;

/// How many copies of the maps a part's `TileSize` holds: one copy is
/// 0.7 m, so the ripples are about 2 cm apart.
const COPIES: f32 = 4.0;
/// Clear glass's opacity (the built-in Glass material's), before a
/// part's Transparency.
const CLEAR_OPACITY: f32 = 0.3;
/// How much of the light behind it coloured glass lets through: as glass
/// (`MaterialFile::glass`), all its colour is that light.
const STAINED_TRANSLUCENCY: f32 = 1.0;

/// The glass as a built-in material, and its material file, when `file`
/// is the project path of either.
pub(crate) fn built_in(file: &str) -> Option<(BuiltInMaterial, MaterialFile)> {
    let stained = file == STAINED_GLASS;
    (stained || file == LEADED_GLASS).then(|| {
        let material = BuiltInMaterial {
            material_file: file.to_owned(),
            color: (
                "assets/textures/finishes/cathedral_glass_color.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/cathedral_glass_color.jpg").as_slice(),
            ),
            normal: (
                "assets/textures/finishes/cathedral_glass_normal.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/cathedral_glass_normal.jpg").as_slice(),
            ),
            rough_ao_metal: (
                "assets/textures/finishes/cathedral_glass_rough_ao.jpg".to_owned(),
                include_bytes!("../../../../assets/finishes/cathedral_glass_rough_ao.jpg")
                    .as_slice(),
            ),
            normal_strength: 1.0,
            tint: [1.0; 3],
        };
        let file = MaterialFile {
            tiling: Some([COPIES, COPIES]),
            opacity: Some(if stained { 1.0 } else { CLEAR_OPACITY }),
            translucency: stained.then_some(STAINED_TRANSLUCENCY),
            glass: stained.then_some(true),
            ..material.file()
        };
        (material, file)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaded_glass_is_clear_and_stained_glass_lets_light_through() {
        assert!(built_in("assets/materials/finishes/Brick.material.json").is_none());
        let (clear, clear_file) = built_in(LEADED_GLASS).unwrap();
        let (stained, stained_file) = built_in(STAINED_GLASS).unwrap();
        assert_eq!(clear.material_file, LEADED_GLASS);
        assert_eq!(stained.material_file, STAINED_GLASS);
        assert_eq!(clear_file.opacity, Some(CLEAR_OPACITY));
        assert_eq!(clear_file.translucency, None);
        assert_eq!(stained_file.translucency, Some(STAINED_TRANSLUCENCY));
        // Lit as glass, not cloth: dark and glossy from outside by day,
        // glowing from inside.
        assert_eq!(stained_file.glass, Some(true));
        assert_eq!(clear_file.glass, None);
        // One set of maps for both, repeated to the ripples' size.
        assert_eq!(clear.paths()[..3], stained.paths()[..3]);
        assert_eq!(stained_file.tiling, Some([COPIES; 2]));
        assert!(
            stained
                .paths()
                .iter()
                .all(|path| path.starts_with("assets/"))
        );
    }
}
