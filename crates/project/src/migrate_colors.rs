//! The format 6 → 7 step of a project upgrade: materials keep a part's
//! colour.
//!
//! Before format 7 the built-in materials' patterns were coloured (Wood
//! brown, Brick red, Slate blue-grey) and multiplied a part's `Color`, so
//! choosing a material changed the colour a part showed. Now each pattern
//! is grey and the part's `Color` is the colour it shows. So every part
//! (and Extrude) of a patterned material in the world, its levels and the
//! prefabs gets the colour it showed, on average
//! (`Material::colour_kept_from_format_6`), and the world looks as it did;
//! a BuildingGenerator's wall, trim and roof colours likewise. A floor
//! plan's pieces are left as they are: their colours were picked as the
//! colours wanted, and drew too dark under the old patterns.

use std::path::Path;

use axcenity_core::{ClassName, Material, Value};
use serde_json::Value as Json;

/// Runs the step on the project in `folder`.
pub(crate) fn migrate(folder: &Path) -> Result<(), String> {
    crate::migrate_animation::upgrade_world_and_prefabs(folder, keep_old_colours)?;
    crate::migrate_animation::upgrade_levels(folder, keep_old_colours)
}

/// A BuildingGenerator's colours before format 7, for one that left them
/// out: its defaults are now the colours these showed.
const OLD_BUILDING_COLOURS: [(&str, [f32; 3]); 3] = [
    ("WallColor", [0.86, 0.78, 0.66]),
    ("TrimColor", [0.55, 0.52, 0.48]),
    ("RoofColor", [0.45, 0.24, 0.2]),
];

/// `class`'s default value of `property` before format 7, as an sRGB
/// colour.
fn default_colour(class: ClassName, property: &str) -> Option<[f32; 3]> {
    if class == ClassName::BuildingGenerator {
        return OLD_BUILDING_COLOURS
            .iter()
            .find(|(name, _)| *name == property)
            .map(|(_, colour)| *colour);
    }
    class
        .default_properties()
        .into_iter()
        .find(|(name, _)| *name == property)
        .and_then(|(_, value)| value.as_color3())
        .map(|color| [color.r, color.g, color.b])
}

/// `class`'s default material in `property`.
fn default_material(class: ClassName, property: &str) -> Option<Material> {
    class
        .default_properties()
        .into_iter()
        .find(|(name, _)| *name == property)
        .and_then(|(_, value)| match value {
            Value::Material(material) => Some(material),
            _ => None,
        })
}

/// Sets `properties`' colour `colour` to what a `material` of it showed
/// before format 7. True if it changed.
fn keep_colour(
    properties: &mut serde_json::Map<String, Json>,
    class: ClassName,
    material: Material,
    colour: &str,
) -> bool {
    if material.pattern_before_format_7().is_none() {
        return false;
    }
    let written = properties.get(colour).and_then(|value| {
        let channels = value.as_array()?;
        let channel = |i: usize| channels.get(i)?.as_f64().map(|c| c as f32);
        Some([channel(0)?, channel(1)?, channel(2)?])
    });
    let Some(old) = written.or_else(|| default_colour(class, colour)) else {
        return false;
    };
    let kept = material.colour_kept_from_format_6(old);
    // Rounded as an editor would write it, so the file reads cleanly.
    let rounded = kept.map(|c| (f64::from(c) * 10_000.0).round() / 10_000.0);
    properties.insert(colour.to_owned(), serde_json::json!(rounded));
    true
}

/// Gives every patterned part node in `json` the colour it showed. Returns
/// true if it changed anything.
fn keep_old_colours(json: &mut Json) -> bool {
    let mut changed = false;
    match json {
        Json::Array(items) => {
            for item in items {
                changed |= keep_old_colours(item);
            }
        }
        Json::Object(fields) => {
            let class = fields
                .get("class")
                .and_then(Json::as_str)
                .and_then(ClassName::from_name);
            if let Some(class) = class {
                if !fields.contains_key("properties") {
                    fields.insert("properties".to_owned(), Json::Object(Default::default()));
                }
                if let Some(Json::Object(properties)) = fields.get_mut("properties") {
                    changed |= keep_node_colours(properties, class);
                }
            }
            for value in fields.values_mut() {
                changed |= keep_old_colours(value);
            }
        }
        _ => {}
    }
    changed
}

/// The material `properties` names in `property`, or `class`'s default.
fn material_of(
    properties: &serde_json::Map<String, Json>,
    class: ClassName,
    property: &str,
) -> Option<Material> {
    match properties.get(property) {
        Some(value) => value.as_str().and_then(Material::from_name),
        None => default_material(class, property),
    }
}

fn keep_node_colours(properties: &mut serde_json::Map<String, Json>, class: ClassName) -> bool {
    // A material file (MaterialVariant) or a SurfaceAppearance draws in
    // its own maps, which never changed.
    let variant = properties
        .get("MaterialVariant")
        .and_then(Json::as_str)
        .is_some_and(|path| !path.is_empty());
    if class.is_part() || class == ClassName::Extrude {
        return match material_of(properties, class, "Material") {
            Some(material) if !variant => keep_colour(properties, class, material, "Color"),
            _ => false,
        };
    }
    if class == ClassName::BuildingGenerator {
        let mut changed = false;
        if let Some(wall) = material_of(properties, class, "WallMaterial") {
            changed |= keep_colour(properties, class, wall, "WallColor");
        }
        // Its trim is Concrete and its roof Slate (procedural `building.rs`).
        changed |= keep_colour(properties, class, Material::Concrete, "TrimColor");
        changed |= keep_colour(properties, class, Material::Slate, "RoofColor");
        return changed;
    }
    false
}

#[cfg(test)]
mod tests {
    use axcenity_platform::fs;

    use axcenity_core::{Color3, World};

    use crate::{MANIFEST_FILE, WORLD_FILE, load};

    use super::*;

    fn colour_of(world: &World, name: &str) -> [f32; 3] {
        let id = world.find_first_child(world.workspace(), name).unwrap();
        let color = world
            .get(id)
            .unwrap()
            .property("Color")
            .and_then(Value::as_color3)
            .unwrap();
        [color.r, color.g, color.b]
    }

    fn default_colour_now(class: ClassName, property: &str) -> [f32; 3] {
        let (_, value) = class
            .default_properties()
            .into_iter()
            .find(|(name, _)| *name == property)
            .unwrap();
        let color = value.as_color3().unwrap();
        [color.r, color.g, color.b]
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002)
    }

    #[test]
    fn an_upgrade_gives_patterned_parts_the_colour_they_showed() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-migrate-colours-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("assets/prefabs")).unwrap();
        fs::create_dir_all(folder.join("levels")).unwrap();
        fs::write(
            folder.join(MANIFEST_FILE),
            "{\"name\": \"Old\", \"format_version\": 6}\n",
        )
        .unwrap();
        let world = r#"{
  "format_version": 1,
  "workspace": {
    "children": [
      { "class": "Part", "name": "Beam", "properties": { "Material": "Wood" } },
      { "class": "Part", "name": "Wall", "properties": {
        "Material": "Brick", "Color": [1, 1, 1] } },
      { "class": "Part", "name": "Toy", "properties": {
        "Material": "Plastic", "Color": [0.2, 0.4, 0.8] } },
      { "class": "Part", "name": "Tiles", "properties": {
        "Material": "Slate", "MaterialVariant": "assets/materials/Tiles.material.json" } },
      { "class": "BuildingGenerator", "name": "House", "properties": {} }
    ]
  }
}
"#;
        fs::write(folder.join(WORLD_FILE), world).unwrap();
        let prefab = r#"{ "format_version": 1, "instances": [
  { "class": "Part", "name": "Crate", "properties": { "Material": "WoodPlanks", "Color": [0.8, 0.7, 0.6] } }
] }
"#;
        fs::write(folder.join("assets/prefabs/Crate.prefab.json"), prefab).unwrap();
        let level = r#"{ "format_version": 1, "workspace": { "children": [
  { "class": "Part", "name": "Floor", "properties": { "Material": "Concrete" } }
] } }
"#;
        fs::write(folder.join("levels/Cellar.world.json"), level).unwrap();

        let project = load(&folder).unwrap();
        let prefab_after = fs::read_to_string(folder.join("assets/prefabs/Crate.prefab.json"));
        let level_after = fs::read_to_string(folder.join("levels/Cellar.world.json"));
        let again = load(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();

        assert_eq!(project.migrated_from, Some(6));
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        let world = &project.world;
        // A grey Wood part showed brown: it's brown now.
        let grey = default_colour(ClassName::Part, "Color").unwrap();
        let beam = colour_of(world, "Beam");
        assert!(close(beam, Material::Wood.colour_kept_from_format_6(grey)));
        assert!(beam[0] > beam[1] && beam[1] > beam[2], "brown: {beam:?}");
        // A white Brick part showed the old pattern's red.
        let wall = colour_of(world, "Wall");
        assert!(wall[0] > 0.6 && wall[1] < 0.5, "red: {wall:?}");
        // Plastic and a part drawn with a material file keep theirs.
        assert!(close(colour_of(world, "Toy"), [0.2, 0.4, 0.8]));
        assert!(close(colour_of(world, "Tiles"), grey));
        // The building's walls (Brick by default), trim and roof.
        let house = world.find_first_child(world.workspace(), "House").unwrap();
        let house_colour = |name| {
            let Some(Value::Color3(Color3 { r, g, b })) =
                world.get(house).unwrap().property(name).cloned()
            else {
                panic!("no {name}");
            };
            [r, g, b]
        };
        let walls = default_colour(ClassName::BuildingGenerator, "WallColor").unwrap();
        assert!(close(
            house_colour("WallColor"),
            Material::Brick.colour_kept_from_format_6(walls)
        ));
        // A new building has those colours from the start.
        let now = default_colour_now(ClassName::BuildingGenerator, "WallColor");
        let kept = Material::Brick.colour_kept_from_format_6(walls);
        assert!(
            now.iter().zip(kept).all(|(a, b)| (a - b).abs() < 0.01),
            "{now:?}"
        );
        assert!(
            prefab_after.unwrap().contains("\"Color\""),
            "the prefab's crate too"
        );
        assert!(
            level_after.unwrap().contains("\"Color\""),
            "and the level's floor"
        );
        // Upgraded once: opening it again changes nothing.
        assert_eq!(again.migrated_from, None);
        assert!(close(colour_of(&again.world, "Beam"), beam));
    }

    #[test]
    fn a_flat_material_keeps_its_colour_and_a_bright_one_stops_at_white() {
        assert_eq!(
            Material::Glass.colour_kept_from_format_6([0.3, 0.6, 0.9]),
            [0.3, 0.6, 0.9]
        );
        // Marble's old pattern was lighter than today's grey: a white part
        // stays white rather than going past it.
        let marble = Material::Marble.colour_kept_from_format_6([1.0, 1.0, 1.0]);
        assert!(marble.iter().all(|&c| c <= 1.0 && c > 0.99), "{marble:?}");
    }
}
