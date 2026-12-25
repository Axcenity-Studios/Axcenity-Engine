//! Style presets (`floor_plan/styles.rs`): each sets real settings of the
//! right type on a plan, its roofs, windows, doors, porches and rooms.

use axcenity_core::{ClassName, Value, World};

use crate::floor_plan::{LIBRARY_FOLDER, OpeningKind, STYLES};
use crate::floor_plan_tests::{floor_plan, make, opening, parts, square};

#[test]
fn every_style_sets_real_settings_of_the_right_type() {
    let mut world = World::new();
    for style in STYLES {
        for (class, kind) in [
            (ClassName::FloorPlan, None),
            (ClassName::PlanRoof, None),
            (ClassName::PlanRoom, None),
            (ClassName::PlanOpening, Some(OpeningKind::Window)),
            (ClassName::PlanOpening, Some(OpeningKind::Door)),
            (ClassName::PlanPorch, None),
        ] {
            let settings = style.settings_for(class, kind);
            assert!(!settings.is_empty(), "{} {class:?}", style.name);
            let id = world.create(class).unwrap();
            for (name, value) in settings {
                let default = world.get(id).unwrap().property(name).cloned();
                let default = default.unwrap_or_else(|| panic!("{} {class:?}.{name}", style.name));
                assert_eq!(
                    std::mem::discriminant(&default),
                    std::mem::discriminant(&value),
                    "{} {class:?}.{name}",
                    style.name
                );
                if let (Value::EnumItem(a), Value::EnumItem(b)) = (&default, &value) {
                    assert_eq!(a.enum_name, b.enum_name, "{name}");
                    let items = axcenity_core::schema::property_enum(&b.enum_name)
                        .unwrap_or_else(|| panic!("{}", b.enum_name))
                        .items;
                    assert!(items.contains(&b.item.as_str()), "{name}: {}", b.item);
                }
                world.set_property(id, name, value).unwrap();
            }
        }
        // A door takes only its leaves' look; a plain opening keeps its
        // own.
        for (name, _) in style.settings_for(ClassName::PlanOpening, Some(OpeningKind::Door)) {
            assert!(
                matches!(name, "LeafMaterialVariant" | "LeafColor"),
                "{} door {name}",
                style.name
            );
        }
        assert!(
            style
                .settings_for(ClassName::PlanOpening, Some(OpeningKind::Opening))
                .is_empty()
        );
    }
    let names: Vec<&str> = STYLES.iter().map(|s| s.name).collect();
    let mut unique = names.clone();
    unique.dedup();
    assert_eq!(names.len(), unique.len());
}

#[test]
fn a_brick_cottage_is_clad_in_brick_under_a_steep_gable_with_double_hung_windows() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let window = opening(&mut world, plan, walls[0], "Window");
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    let style = STYLES.iter().find(|s| s.name == "Brick Cottage").unwrap();
    for (id, class, kind) in [
        (plan, ClassName::FloorPlan, None),
        (roof, ClassName::PlanRoof, None),
        (window, ClassName::PlanOpening, Some(OpeningKind::Window)),
    ] {
        for (name, value) in style.settings_for(class, kind) {
            world.set_property(id, name, value).unwrap();
        }
    }
    make(&mut world);
    let made = parts(&world, &walls);
    assert!(made.iter().any(|(n, ..)| n == "Cladding"));
    assert!(made.iter().any(|(n, ..)| n == "Plinth"));
    let window_parts = parts(&world, &[window]);
    assert_eq!(
        window_parts.iter().filter(|(n, ..)| n == "Glass").count(),
        4,
        "two over two"
    );
    assert!(parts(&world, &[roof]).iter().any(|(n, ..)| n == "Gable"));
}

#[test]
fn every_style_sets_each_material_file_so_the_next_style_replaces_it() {
    for style in STYLES {
        for (class, kind, name) in [
            (ClassName::FloorPlan, None, "TrimMaterialVariant"),
            (ClassName::PlanRoom, None, "FloorMaterialVariant"),
            (
                ClassName::PlanOpening,
                Some(OpeningKind::Door),
                "LeafMaterialVariant",
            ),
            (ClassName::PlanPorch, None, "DeckMaterialVariant"),
            (ClassName::PlanPorch, None, "PostMaterialVariant"),
        ] {
            let set = style.settings_for(class, kind);
            let Some((_, Value::String(path))) = set.iter().find(|(n, _)| *n == name) else {
                panic!("{} sets no {name}", style.name);
            };
            assert!(
                path.is_empty()
                    || (path.starts_with(LIBRARY_FOLDER) && path.ends_with(".material.json")),
                "{} {name}: {path}",
                style.name
            );
        }
        assert!(!style.material_files().is_empty(), "{}", style.name);
    }
    let farmhouse = STYLES
        .iter()
        .find(|s| s.name == "Modern Farmhouse")
        .unwrap();
    for name in ["Light oak planks", "Painted board and batten"] {
        assert!(
            farmhouse
                .material_files()
                .contains(&format!("{LIBRARY_FOLDER}/{name}.material.json")),
            "{name}"
        );
    }
}
