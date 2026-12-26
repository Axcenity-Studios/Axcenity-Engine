//! The architectural materials that come with the editor (Paul's
//! 2026-12-24 list): floors first, in shelves the material picker shows as
//! its own groups. Their maps are built in (`assets/architecture/`, made by
//! its `bake.py`) and written into the project, with a material file, the
//! first time one is picked (`built_in_materials.rs`).
//!
//! Each one's maps cover one copy of it at its real size (`size_m`), and
//! its material file repeats them to fit: a part's `TileSize` (8 units,
//! 2.8 m) holds 2.8 / `size_m` copies, so planks and tiles come out their
//! real size on any part or floor without changing its tiling.

use std::path::PathBuf;

use axcenity_core::units::METRES_PER_UNIT;
use eframe::egui;

use super::EditorApp;
use super::built_in_materials::{self, BuiltInMaterial};

/// Where the materials' files go in a project.
const MATERIAL_FOLDER: &str = axcenity_procedural::floor_plan::LIBRARY_FOLDER;
const TEXTURE_FOLDER: &str = "assets/textures/architecture";

/// Metres a part's default `TileSize` (8 units) covers.
const TILE_METRES: f32 = (8.0 * METRES_PER_UNIT) as f32;

/// The picker groups the materials are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Shelf {
    Floors,
    Trim,
    Counters,
    Site,
}

impl Shelf {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Shelf::Floors => axcenity_locale::tr("Floors"),
            Shelf::Trim => axcenity_locale::tr("Trim & doors"),
            Shelf::Counters => axcenity_locale::tr("Counters & wet areas"),
            Shelf::Site => axcenity_locale::tr("Porch & site"),
        }
    }
}

/// One material.
#[derive(Debug)]
pub(crate) struct Entry {
    pub shelf: Shelf,
    /// Its maps' names (`<stem>_color.jpg`…).
    pub stem: &'static str,
    /// What the picker calls it (sentence case).
    pub name: &'static str,
    /// What it is, for the hover.
    pub tip: &'static str,
    /// Metres across (and down) one copy of its maps covers.
    pub size_m: f32,
    /// Below 1, see-through (glass).
    pub opacity: f32,
    maps: [&'static [u8]; 3],
}

macro_rules! library {
    ($(($shelf:ident, $stem:literal, $name:literal, $size:literal, $tip:literal $(, opacity $opacity:literal)?)),* $(,)?) => {
        [$(
            Entry {
                shelf: Shelf::$shelf,
                stem: $stem,
                name: $name,
                tip: $tip,
                size_m: $size,
                // The opacity given, else solid.
                opacity: [$($opacity,)? 1.0][0],
                maps: [
                    include_bytes!(concat!("../../../../assets/architecture/", $stem, "_color.jpg")).as_slice(),
                    include_bytes!(concat!("../../../../assets/architecture/", $stem, "_normal.jpg")).as_slice(),
                    include_bytes!(concat!("../../../../assets/architecture/", $stem, "_rough_ao.jpg")).as_slice(),
                ],
            },
        )*]
    };
}

/// Every material, in the picker's order. `size_m` is the source's own
/// measured size (README.md in `assets/architecture/`).
pub(crate) static LIBRARY: [Entry; 38] = library![
    (
        Floors,
        "light_oak_planks",
        "Light oak planks",
        1.7,
        "Pale oak boards, about 20 cm wide, in random lengths."
    ),
    (
        Floors,
        "dark_walnut_planks",
        "Dark walnut planks",
        1.5,
        "Narrow strips of dark walnut with a soft sheen."
    ),
    (
        Floors,
        "herringbone_parquet",
        "Herringbone parquet",
        3.4,
        "Oak blocks laid in a herringbone."
    ),
    (
        Floors,
        "large_porcelain_tile",
        "Large porcelain tile",
        2.4,
        "Matte 60 cm porcelain squares with thin joints. Tint it with the floor's color."
    ),
    (
        Floors,
        "checkerboard_tile",
        "Checkerboard tile",
        2.1,
        "Black and cream marble squares in a checkerboard."
    ),
    (
        Floors,
        "terracotta_tile",
        "Terracotta tile",
        2.08,
        "Fired clay squares, each its own shade."
    ),
    (
        Floors,
        "hexagon_mosaic",
        "Hexagon mosaic",
        0.45,
        "Small white marble hexagons, as on a bathroom floor."
    ),
    (
        Floors,
        "travertine_slab",
        "Travertine slab",
        1.2,
        "Honed travertine in 60 cm slabs."
    ),
    (
        Floors,
        "low_pile_carpet",
        "Low-pile carpet",
        1.7,
        "A short, soft cut pile. Tint it with the floor's color."
    ),
    (
        Floors,
        "loop_carpet",
        "Loop carpet",
        0.4,
        "A hard-wearing woven loop, as in offices. Tint it with the floor's color."
    ),
    (
        Floors,
        "polished_concrete",
        "Polished concrete",
        2.0,
        "A ground and sealed slab with its stones showing."
    ),
    (
        Floors,
        "garage_epoxy",
        "Garage epoxy",
        1.89,
        "A glossy epoxy coat with colored flakes."
    ),
    (
        Floors,
        "vinyl_sheet",
        "Vinyl sheet",
        2.0,
        "Seamless sheet vinyl. Tint it with the floor's color."
    ),
    (
        Trim,
        "painted_satin_wood",
        "Painted wood",
        1.0,
        "Wood under satin paint, its grain just showing. Tint it with the part's color."
    ),
    (
        Trim,
        "stained_oak",
        "Stained oak",
        1.83,
        "Oak with a clear honey stain, its grain along the part."
    ),
    (
        Trim,
        "dark_walnut",
        "Dark walnut",
        1.0,
        "Fine-grained walnut with an oiled finish."
    ),
    (
        Trim,
        "matte_black_metal",
        "Matte black metal",
        0.5,
        "Black powder-coated steel, as on window frames and railings."
    ),
    (
        Trim,
        "brushed_brass",
        "Brushed brass",
        0.5,
        "Brass brushed to a soft satin shine, as on handles and fixtures."
    ),
    (
        Trim,
        "brushed_stainless",
        "Brushed stainless",
        0.5,
        "Brushed stainless steel, as on hardware and appliances."
    ),
    (
        Trim,
        "clear_glass",
        "Clear glass",
        1.0,
        "Clear window glass. Tint it with the part's color.",
        opacity 0.15
    ),
    (
        Trim,
        "frosted_glass",
        "Frosted glass",
        1.0,
        "Acid-etched glass: light comes through, but what's behind only shows as a faint shadow.",
        opacity 0.85
    ),
    (
        Counters,
        "honed_quartz",
        "Honed quartz",
        1.2,
        "White engineered quartz with faint grey veins, honed to a soft sheen."
    ),
    (
        Counters,
        "soapstone",
        "Soapstone",
        1.2,
        "Dark grey-green soapstone with pale veins, smooth and matte, as on counters and sinks."
    ),
    (
        Counters,
        "terrazzo",
        "Terrazzo",
        0.6,
        "Chips of marble set in pale cement and ground smooth. Tint it with the part's color."
    ),
    (
        Counters,
        "butcher_block",
        "Butcher block",
        0.6,
        "Oiled maple strips glued edge to edge, for counters and islands."
    ),
    (
        Counters,
        "subway_tile",
        "Subway tile",
        0.6,
        "Glossy white 75 by 150 mm wall tiles in running bond, for backsplashes and showers."
    ),
    (
        Site,
        "deck_boards",
        "Deck boards",
        1.8,
        "Weathered wood decking with gaps between the boards, for porches and decks."
    ),
    (
        Site,
        "stamped_concrete",
        "Stamped concrete",
        1.95,
        "Concrete pressed with a stone pattern, in one warm grey. Tint it with the part's color."
    ),
    (
        Site,
        "bluestone_flagstone",
        "Bluestone flagstone",
        2.09,
        "Blue-grey stones of every shape set in grey mortar, for patios and paths."
    ),
    (
        Site,
        "brick_pavers",
        "Brick pavers",
        1.87,
        "Clay pavers in running bond, for walks, patios and drives."
    ),
    (
        Site,
        "pea_gravel",
        "Pea gravel",
        2.0,
        "Small rounded stones, loose, for paths and beds."
    ),
    (
        Site,
        "poured_concrete",
        "Poured concrete",
        2.0,
        "Concrete cast against forms, with tie holes, for foundations and walls."
    ),
    (
        Site,
        "formed_concrete",
        "Formed concrete",
        2.71,
        "Concrete cast against plywood forms: faint panel lines, tie holes and small pits, for walls, steps and stair sides."
    ),
    (
        Site,
        "honed_granite",
        "Honed granite",
        1.0,
        "Grey salt-and-pepper granite, honed smooth, for steps, sills and counters."
    ),
    (
        Site,
        "galvanized_steel",
        "Galvanized steel",
        0.5,
        "Weathered hot-dip galvanized steel, dull neutral grey zinc in small spangles, for stair channels, grating, rails and posts outdoors."
    ),
    (
        Site,
        "new_deck_boards",
        "New deck boards",
        1.8,
        "New pressure-treated decking, light honey brown, with gaps between the boards, for decks, porches and their stairs."
    ),
    (
        Site,
        "painted_lap_siding",
        "Painted lap siding",
        1.2,
        "White painted boards lapped one over the next, 15 cm showing, as on clapboard houses. Tint it with the part's color."
    ),
    (
        Site,
        "painted_board_and_batten",
        "Painted board and batten",
        1.2,
        "White painted boards up the wall with narrow battens over their joints, as farmhouse siding. Tint it with the part's color."
    ),
];

/// The material whose maps are `stem`.
pub(crate) fn entry(stem: &str) -> Option<&'static Entry> {
    LIBRARY.iter().find(|entry| entry.stem == stem)
}

/// The material whose project file is `path`.
pub(crate) fn of_file(path: &str) -> Option<&'static Entry> {
    LIBRARY.iter().find(|entry| entry.material_file() == path)
}

/// The materials on `shelf`.
pub(crate) fn on(shelf: Shelf) -> impl Iterator<Item = &'static Entry> {
    LIBRARY.iter().filter(move |entry| entry.shelf == shelf)
}

impl Entry {
    /// Its material file's project path.
    pub(crate) fn material_file(&self) -> String {
        format!("{MATERIAL_FOLDER}/{}.material.json", self.name)
    }

    /// Whether its grain or brushing runs one way, up its maps, so a
    /// part it's put on is turned to run it along its length
    /// ([`turn_grain`]).
    pub(crate) fn runs_along(&self) -> bool {
        matches!(
            self.stem,
            "painted_satin_wood"
                | "stained_oak"
                | "dark_walnut"
                | "brushed_brass"
                | "brushed_stainless"
                | "butcher_block"
                | "deck_boards"
                | "new_deck_boards"
        )
    }

    /// How often its maps repeat over a part's `TileSize`.
    pub(crate) fn tiling(&self) -> f32 {
        TILE_METRES / self.size_m
    }

    /// Its maps and material file, as built in.
    pub(crate) fn built_in(&self) -> BuiltInMaterial {
        let map = |kind: &str, bytes| (format!("{TEXTURE_FOLDER}/{}_{kind}.jpg", self.stem), bytes);
        BuiltInMaterial {
            material_file: self.material_file(),
            color: map("color", self.maps[0]),
            normal: map("normal", self.maps[1]),
            rough_ao_metal: map("rough_ao", self.maps[2]),
            normal_strength: 1.0,
            tint: [1.0; 3],
        }
    }

    /// Its material file as written into a project.
    pub(crate) fn file(&self) -> axcenity_assets::MaterialFile {
        let mut file = self.built_in().file();
        file.tiling = Some([self.tiling(); 2]);
        file.opacity = (self.opacity < 1.0).then_some(self.opacity);
        file
    }
}

/// Turns `id`'s textures so a material whose grain or brushing runs up
/// its maps (wood, brushed metal, as the built-in Wood's grain does) runs
/// along the part: across (90°) on a part lying down, such as a baseboard
/// or a rail, and left upright on one taller than it is wide and deep,
/// such as a door, a casing's leg or a post. A part's faces take their
/// coordinates from its own sides, so this is the one turn that puts the
/// grain along the length of each long face.
/// A part already turned (by hand, or by an earlier wood) keeps its turn,
/// and every other material leaves it alone.
pub(crate) fn turn_grain(
    world: &mut axcenity_core::World,
    id: axcenity_core::InstanceId,
    path: &str,
) {
    use axcenity_core::Value;
    let runs_along = LIBRARY
        .iter()
        .any(|entry| entry.runs_along() && entry.material_file() == path);
    if !runs_along {
        return;
    }
    let Some(size) = world
        .get(id)
        .and_then(|part| part.property("Size"))
        .and_then(Value::as_vector3)
    else {
        return;
    };
    let turned = world
        .get(id)
        .and_then(|part| part.property("TextureRotation"))
        .and_then(Value::as_number)
        .is_some_and(|degrees| degrees != 0.0);
    if turned {
        return;
    }
    let upright = size.y > size.x && size.y > size.z;
    if !upright {
        let _ = world.set_property(id, "TextureRotation", Value::Number(90.0));
    }
}

/// Whether `path` is one of these materials' files (the picker shows them
/// in their own groups, not under This project).
pub(crate) fn is_library_file(path: &str) -> bool {
    path.starts_with(MATERIAL_FOLDER) && LIBRARY.iter().any(|entry| entry.material_file() == path)
}

/// A small picture of `entry`: up to 1.2 m of it, its pattern at its real
/// size, made once.
pub(crate) fn thumbnail(ctx: &egui::Context, entry: &'static Entry) -> Option<egui::TextureHandle> {
    const SIDE: usize = 48;
    // Kept in the context that draws it, as a texture belongs to one
    // context (a picture made for another draws blank).
    let id = egui::Id::new(("architecture thumbnail", entry.stem));
    if let Some(kept) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        return kept;
    }
    let made = (|| {
        let image = image::load_from_memory(entry.maps[0]).ok()?;
        // Enough pixels a copy that each of the picture's is an average.
        // Up to 1.2 m, less of a fine one so its pattern still shows.
        let copies = (entry.size_m * 0.6).clamp(0.25, 1.2) / entry.size_m;
        let across = ((SIDE as f32 / copies).ceil() as u32).clamp(8, image.width());
        let small = image
            .resize_exact(across, across, image::imageops::FilterType::Triangle)
            .to_rgba8();
        let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let at = |i: usize| {
                    let copy = (i as f32 + 0.5) / SIDE as f32 * copies;
                    ((copy.fract() * across as f32) as u32).min(across - 1)
                };
                pixels.extend_from_slice(&small.get_pixel(at(x), at(y)).0);
            }
        }
        let picture = egui::ColorImage::from_rgba_unmultiplied([SIDE, SIDE], &pixels);
        Some(ctx.load_texture(
            format!("architecture-{}", entry.stem),
            picture,
            egui::TextureOptions::LINEAR,
        ))
    })();
    ctx.data_mut(|d| d.insert_temp(id, made.clone()));
    made
}

impl EditorApp {
    /// Writes `entry`'s maps and material file into the open project if
    /// they aren't there, and has them read afresh. Gives its material
    /// file's path, unless there's no project to write it to.
    pub(crate) fn install_architectural_material(
        &mut self,
        entry: &'static Entry,
    ) -> Option<String> {
        let folder: PathBuf = self.project.as_ref()?.folder.clone();
        let material = entry.built_in();
        match built_in_materials::install_as(&folder, &material, &entry.file()) {
            Ok(true) => {
                for path in material.paths() {
                    self.assets.forget(path);
                }
                self.asset_browser.refresh();
            }
            Ok(false) => {}
            Err(err) => {
                self.output.error(format!(
                    "Could not add {} to the project: {err}",
                    entry.name
                ));
                return None;
            }
        }
        Some(entry.material_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_has_its_maps_and_a_believable_size() {
        let mut names = std::collections::HashSet::new();
        for entry in &LIBRARY {
            assert!(names.insert(entry.name), "{} twice", entry.name);
            assert!((0.1..=5.0).contains(&entry.size_m), "{}", entry.stem);
            for map in entry.maps {
                let image = image::load_from_memory(map).unwrap();
                assert_eq!(
                    (image.width(), image.height()),
                    (1024, 1024),
                    "{}",
                    entry.stem
                );
            }
            // Sentence case, as the picker's other names are.
            let rest: String = entry.name.chars().skip(1).collect();
            assert_eq!(rest, rest.to_lowercase(), "{}", entry.name);
        }
    }

    #[test]
    fn glass_is_see_through_and_only_the_bare_metals_are_metal() {
        for entry in &LIBRARY {
            let glass = entry.stem.ends_with("_glass");
            assert_eq!(entry.file().opacity.is_some(), glass, "{}", entry.stem);
            // Metalness is the packed map's blue.
            let packed = image::load_from_memory(entry.maps[2]).unwrap().to_rgb8();
            let blue = packed.pixels().map(|p| u32::from(p[2])).sum::<u32>() / (1024 * 1024);
            let metal = entry.stem.starts_with("brushed_");
            // Weathered zinc is dull: partly metal, so it doesn't mirror
            // the sky's blue.
            if entry.stem == "galvanized_steel" {
                assert!((60..=120).contains(&blue), "{}: {blue}", entry.stem);
                continue;
            }
            assert_eq!(blue > 200, metal, "{}: {blue}", entry.stem);
            assert!(metal || blue < 20, "{}: {blue}", entry.stem);
        }
        assert_eq!(on(Shelf::Trim).count(), 8);
        assert_eq!(on(Shelf::Counters).count(), 5);
        assert_eq!(on(Shelf::Site).count(), 12);
    }

    #[test]
    fn wood_trim_runs_its_grain_along_a_door_and_a_baseboard() {
        use axcenity_core::{ClassName, Value, Vector3, World};
        let oak = entry("stained_oak").unwrap().material_file();
        let mut world = World::new();
        let part = |world: &mut World, size: Vector3| {
            let id = world.create(ClassName::Part).unwrap();
            world
                .set_property(id, "Size", Value::Vector3(size))
                .unwrap();
            id
        };
        let door = part(&mut world, Vector3::new(2.6, 6.0, 0.1));
        let baseboard = part(&mut world, Vector3::new(12.0, 0.35, 0.1));
        // Turned by hand: another wood keeps the user's turn.
        let turned = part(&mut world, Vector3::new(2.6, 6.0, 0.1));
        world
            .set_property(turned, "TextureRotation", Value::Number(30.0))
            .unwrap();
        let tile = part(&mut world, Vector3::new(1.0, 3.0, 1.0));
        world
            .set_property(tile, "TextureRotation", Value::Number(45.0))
            .unwrap();
        turn_grain(&mut world, door, &oak);
        turn_grain(&mut world, baseboard, &oak);
        turn_grain(&mut world, turned, &oak);
        // A butcher block top runs its strips along the counter.
        let counter = part(&mut world, Vector3::new(8.0, 0.12, 1.8));
        turn_grain(
            &mut world,
            counter,
            &entry("butcher_block").unwrap().material_file(),
        );
        // Not a material with a grain: its turn is the user's.
        turn_grain(
            &mut world,
            tile,
            &entry("checkerboard_tile").unwrap().material_file(),
        );
        let turn = |id| {
            world
                .get(id)
                .unwrap()
                .property("TextureRotation")
                .and_then(Value::as_number)
        };
        assert_eq!(turn(door), Some(0.0));
        assert_eq!(turn(baseboard), Some(90.0));
        assert_eq!(turn(turned), Some(30.0));
        assert_eq!(turn(counter), Some(90.0));
        assert_eq!(turn(tile), Some(45.0));
    }

    #[test]
    fn a_material_file_repeats_its_maps_at_their_real_size() {
        let mosaic = entry("hexagon_mosaic").unwrap();
        let file = mosaic.file();
        // 2.8 m of part holds 2.8 / 0.45 copies of a 0.45 m mosaic.
        let tiling = file.tiling.unwrap();
        assert!((tiling[0] - 2.8 / 0.45).abs() < 1e-3, "{tiling:?}");
        assert_eq!(tiling[0], tiling[1]);
        assert_eq!(
            file.maps.color.unwrap().path.as_deref(),
            Some("assets/textures/architecture/hexagon_mosaic_color.jpg")
        );
        assert!(is_library_file(&mosaic.material_file()));
        assert!(!is_library_file(
            "assets/materials/architecture/Mine.material.json"
        ));
    }

    #[test]
    fn picking_one_writes_it_into_the_project_once() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-architecture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let walnut = entry("dark_walnut_planks").unwrap();
        assert!(
            built_in_materials::install_as(&folder, &walnut.built_in(), &walnut.file()).unwrap()
        );
        let text = std::fs::read_to_string(folder.join(walnut.material_file())).unwrap();
        let file = axcenity_assets::parse_material(&text).unwrap();
        assert!(file.tiling.is_some());
        assert!(
            !built_in_materials::install_as(&folder, &walnut.built_in(), &walnut.file()).unwrap()
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
