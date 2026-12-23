//! The built-in wear decals: cracks, a patched pothole, worn lane paint,
//! tyre marks, an oil stain, gravel and leaves along a curb, and a worn
//! dirt trail, each a projected decal with a colour picture, a normal map,
//! a roughness map and a height map (`assets/decals/README.md`).
//!
//! This is the plain data about them (names, files, real sizes, how each
//! lies), so the editor's Insert menu and Scatter palette and the road
//! generator place them the same way. The editor writes their files into a
//! project (`app/wear_decals.rs`); everything here only names them.

use axcenity_core::{Color3, Value, Vector3};

/// Where a project keeps the wear decals' maps.
pub const WEAR_DECAL_FOLDER: &str = "assets/decals";

/// Units in a metre (1 unit = 0.35 m).
const UNITS_A_METRE: f32 = 1.0 / 0.35;

/// One of the built-in wear decals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WearDecal {
    AsphaltCracks,
    ConcreteCracks,
    PatchedPothole,
    WornLanePaint,
    /// The same maps as [`WearDecal::WornLanePaint`], tinted yellow.
    WornYellowLine,
    TireMarks,
    OilStain,
    CurbGravel,
    CurbLeaves,
    DirtTrail,
}

/// The four maps of a wear decal, as paths in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WearDecalFiles {
    /// sRGB colour, with where it shows in alpha (`Texture`).
    pub color: String,
    /// OpenGL normal map (`NormalMap`).
    pub normal: String,
    /// Roughness in red (`RoughnessMap`).
    pub roughness: String,
    /// Height in red, light at the surface (`HeightMap`).
    pub height: String,
}

impl WearDecalFiles {
    /// The paths, in the order color, normal, roughness, height.
    pub fn all(&self) -> [&str; 4] {
        [&self.color, &self.normal, &self.roughness, &self.height]
    }
}

impl WearDecal {
    pub const ALL: [WearDecal; 10] = [
        WearDecal::AsphaltCracks,
        WearDecal::ConcreteCracks,
        WearDecal::PatchedPothole,
        WearDecal::WornLanePaint,
        WearDecal::WornYellowLine,
        WearDecal::TireMarks,
        WearDecal::OilStain,
        WearDecal::CurbGravel,
        WearDecal::CurbLeaves,
        WearDecal::DirtTrail,
    ];

    /// The name a placed decal gets, such as `AsphaltCracks`.
    pub fn name(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "AsphaltCracks",
            WearDecal::ConcreteCracks => "ConcreteCracks",
            WearDecal::PatchedPothole => "PatchedPothole",
            WearDecal::WornLanePaint => "WornLanePaint",
            WearDecal::WornYellowLine => "WornYellowLine",
            WearDecal::TireMarks => "TireMarks",
            WearDecal::OilStain => "OilStain",
            WearDecal::CurbGravel => "CurbGravel",
            WearDecal::CurbLeaves => "CurbLeaves",
            WearDecal::DirtTrail => "DirtTrail",
        }
    }

    /// Its name in a menu.
    pub fn label(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => "Asphalt cracks",
            WearDecal::ConcreteCracks => "Concrete cracks",
            WearDecal::PatchedPothole => "Patched pothole",
            WearDecal::WornLanePaint => "Worn lane paint",
            WearDecal::WornYellowLine => "Worn yellow line",
            WearDecal::TireMarks => "Tire marks",
            WearDecal::OilStain => "Oil stain",
            WearDecal::CurbGravel => "Gravel along a curb",
            WearDecal::CurbLeaves => "Dirt and leaves along a curb",
            WearDecal::DirtTrail => "Worn dirt trail",
        }
    }

    /// What it is and how it lies, for a menu item's tip.
    pub fn description(self) -> &'static str {
        match self {
            WearDecal::AsphaltCracks => {
                "A patch of alligator cracking with two long cracks through it, 3 m across: \
                 grooves with ravelled edges and grime along them."
            }
            WearDecal::ConcreteCracks => {
                "Long, branching cracks across a concrete slab, 3 m across, with small chips \
                 broken out of their edges."
            }
            WearDecal::PatchedPothole => {
                "A pothole filled with newer asphalt and sealed round with tar, 1.6 m long, \
                 with a small open pothole and cracks beside it."
            }
            WearDecal::WornLanePaint => {
                "A 3 m dash of white lane line 12 cm wide, worn off the asphalt's grains. Set \
                 its Color to tint it."
            }
            WearDecal::WornYellowLine => {
                "The worn lane line in yellow, for a centre line: a 3 m dash 12 cm wide."
            }
            WearDecal::TireMarks => {
                "A car's skid marks, two tyres 1.55 m apart, 4 m long along the decal's width."
            }
            WearDecal::OilStain => {
                "A dark oil stain 1.2 m across, glossy where it's fresh, with drops round it."
            }
            WearDecal::CurbGravel => {
                "Grit and gravel swept against a curb, 3 m long, thinning to single stones \
                 away from it. Its top edge goes against the curb."
            }
            WearDecal::CurbLeaves => {
                "Dirt washed against a curb with fallen leaves in it, 3 m long. Its top edge \
                 goes against the curb."
            }
            WearDecal::DirtTrail => {
                "A worn dirt trail 4 m long and about 85 cm wide, trodden lower in the middle, \
                 its edges breaking up into the ground."
            }
        }
    }

    /// The decal whose maps it uses (its own, but for the yellow line).
    fn maps_of(self) -> WearDecal {
        match self {
            WearDecal::WornYellowLine => WearDecal::WornLanePaint,
            other => other,
        }
    }

    /// Its maps' paths in the project, such as
    /// `assets/decals/AsphaltCracks_color.png`.
    pub fn files(self) -> WearDecalFiles {
        let stem = self.maps_of().name();
        let path = |suffix: &str| format!("{WEAR_DECAL_FOLDER}/{stem}_{suffix}");
        WearDecalFiles {
            color: path("color.png"),
            normal: path("normal.jpg"),
            roughness: path("roughness.jpg"),
            height: path("height.jpg"),
        }
    }

    /// The decal whose colour picture is at `path` (as [`files`](Self::files)
    /// names it), if any. The yellow line's picture is the lane paint's.
    pub fn from_picture(path: &str) -> Option<WearDecal> {
        WearDecal::ALL
            .into_iter()
            .find(|decal| decal.files().color == path)
    }

    /// Its real width and height in units: the picture's width runs along
    /// a road, a track or a curb, for those that lie along one.
    pub fn size(self) -> [f32; 2] {
        let metres = match self.maps_of() {
            WearDecal::AsphaltCracks | WearDecal::ConcreteCracks => [3.0, 3.0],
            WearDecal::PatchedPothole => [1.6, 1.2],
            WearDecal::WornLanePaint | WearDecal::WornYellowLine => [3.0, 0.375],
            WearDecal::TireMarks | WearDecal::DirtTrail => [4.0, 2.0],
            WearDecal::OilStain => [1.2, 1.2],
            WearDecal::CurbGravel | WearDecal::CurbLeaves => [3.0, 0.75],
        };
        metres.map(|m| m * UNITS_A_METRE)
    }

    /// Units its height map's darkest point lies below the surface (its
    /// `Depth`): how deep a crack, a patch or a trail's middle is.
    pub fn depth(self) -> f32 {
        let metres = match self.maps_of() {
            WearDecal::AsphaltCracks => 0.02,
            WearDecal::ConcreteCracks => 0.015,
            WearDecal::PatchedPothole => 0.03,
            WearDecal::CurbGravel => 0.012,
            WearDecal::CurbLeaves => 0.01,
            WearDecal::DirtTrail => 0.05,
            _ => 0.0,
        };
        metres * UNITS_A_METRE
    }

    /// Whether its picture's top edge goes against a curb (the box's +Y):
    /// what gathers along one.
    pub fn against_curb(self) -> bool {
        matches!(self, WearDecal::CurbGravel | WearDecal::CurbLeaves)
    }

    /// Whether its width is meant to run along a road or a path (so it
    /// shouldn't be turned at random): lines, tracks, curbs and trails.
    pub fn runs_along(self) -> bool {
        matches!(
            self,
            WearDecal::WornLanePaint
                | WearDecal::WornYellowLine
                | WearDecal::TireMarks
                | WearDecal::CurbGravel
                | WearDecal::CurbLeaves
                | WearDecal::DirtTrail
        )
    }

    /// Its tint (`Color`): white but for the yellow line.
    pub fn color(self) -> Color3 {
        match self {
            WearDecal::WornYellowLine => Color3::new(0.93, 0.72, 0.16),
            _ => Color3::new(1.0, 1.0, 1.0),
        }
    }

    /// How deep its box is, in units: 35% of its longer side, from 1 to 4
    /// (as the Scatter pane's decals), deep enough to follow a bumpy road
    /// without reaching a curb's top.
    pub fn box_depth(self) -> f32 {
        let [width, height] = self.size();
        (width.max(height) * 0.35).clamp(1.0, 4.0)
    }

    /// The ProjectedDecal properties that make it, but for where it is
    /// (`Position`, `Orientation`): its maps, size, tint and depth.
    /// `scale` multiplies its real size.
    pub fn properties(self, scale: f32) -> Vec<(&'static str, Value)> {
        let files = self.files();
        let [width, height] = self.size().map(|side| side * scale);
        let string = |path: String| Value::String(path);
        vec![
            ("Texture", string(files.color)),
            ("NormalMap", string(files.normal)),
            ("RoughnessMap", string(files.roughness)),
            ("HeightMap", string(files.height)),
            ("Color", Value::Color3(self.color())),
            (
                "Size",
                Value::Vector3(Vector3::new(width, height, self.box_depth())),
            ),
            ("Depth", Value::Number(f64::from(self.depth() * scale))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::{ClassName, World};

    use super::*;

    #[test]
    fn every_wear_decal_has_its_own_name_files_and_a_real_size() {
        let mut names = std::collections::HashSet::new();
        for decal in WearDecal::ALL {
            assert!(names.insert(decal.name()), "{decal:?}");
            assert!(decal.description().len() > 40, "{decal:?}");
            let files = decal.files();
            for path in files.all() {
                assert!(path.starts_with("assets/decals/"), "{path}");
            }
            let [width, height] = decal.size();
            assert!(
                width >= height && height > 0.5,
                "{decal:?}: {width} x {height}"
            );
            assert!(decal.box_depth() >= 1.0 && decal.box_depth() <= 4.0);
        }
        // Lines, tracks, curbs and trails run along their width.
        assert!(WearDecal::CurbGravel.runs_along() && WearDecal::CurbGravel.against_curb());
        assert!(!WearDecal::OilStain.runs_along());
        // The yellow line is the lane paint, tinted.
        assert_eq!(
            WearDecal::WornYellowLine.files(),
            WearDecal::WornLanePaint.files()
        );
        assert_ne!(
            WearDecal::WornYellowLine.color(),
            WearDecal::WornLanePaint.color()
        );
        assert_eq!(
            WearDecal::from_picture("assets/decals/TireMarks_color.png"),
            Some(WearDecal::TireMarks)
        );
        assert_eq!(WearDecal::from_picture("assets/decals/Other.png"), None);
    }

    #[test]
    fn a_wear_decals_properties_make_a_projected_decal_of_it() {
        let mut world = World::new();
        let id = world.create(ClassName::ProjectedDecal).unwrap();
        for (name, value) in WearDecal::PatchedPothole.properties(2.0) {
            world.set_property(id, name, value).unwrap();
        }
        let decal = world.get(id).unwrap();
        assert_eq!(
            decal.property("HeightMap").and_then(Value::as_str),
            Some("assets/decals/PatchedPothole_height.jpg")
        );
        let size = decal.property("Size").and_then(Value::as_vector3).unwrap();
        // 1.6 m, twice over.
        assert!((size.x - 3.2 / 0.35).abs() < 1e-3, "{size:?}");
        let depth = decal.property("Depth").and_then(Value::as_number).unwrap();
        assert!((depth - 0.06 / 0.35).abs() < 1e-4, "{depth}");
    }
}
