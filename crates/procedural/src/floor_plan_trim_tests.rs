//! Trim sheets on a floor plan: with `TrimSheet` set, baseboards, crowns,
//! frames and ledges are MeshParts with box models of their own whose
//! texture coordinates pick their role's strip out of the sheet.

use axcenity_assets::{Assets, Image};
use axcenity_core::{ClassName, Value, World};

use crate::Generators;
use crate::floor_plan_tests::{floor_plan, opening, room, square};

/// Assets in a folder of their own holding `Oak.trim.json` (a baseboard
/// strip from 1024 to 1280 of 2048, and a casing strip) and its texture.
fn sheet_assets(format: u32) -> Assets {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-trim-test-{}-{format}",
        axcenity_platform::process_id()
    ));
    let textures = folder.join("textures/Oak");
    std::fs::create_dir_all(&textures).unwrap();
    std::fs::write(
        textures.join("Oak.trim.json"),
        format!(
            r#"{{"format": {format}, "width": 2048, "height": 2048, "units_across": 8,
               "strips": [
                 {{"name": "Skirting", "role": "baseboard", "v0": 1024, "v1": 1280, "height_units": 0.6}},
                 {{"name": "Casing", "role": "casing", "v0": 0, "v1": 256, "height_units": 0.3}}
               ]}}"#
        ),
    )
    .unwrap();
    let assets = Assets::new(&folder);
    assets.put_texture("textures/Oak/Oak.png", Image::new(2, 2, vec![200; 16]));
    assets
}

fn house(world: &mut World) -> (axcenity_core::InstanceId, axcenity_core::InstanceId) {
    let plan = floor_plan(world);
    world
        .set_property(
            plan,
            "TrimSheet",
            Value::String("textures/Oak/Oak.trim.json".to_owned()),
        )
        .unwrap();
    let walls = square(world, plan);
    let door = opening(world, plan, walls[0], "Door");
    for (name, value) in [("Sill", 0.0), ("Height", 7.0), ("Offset", 10.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    let id = room(world, plan, (10.0, 10.0));
    for name in ["Baseboard", "Crown"] {
        world.set_property(id, name, Value::Bool(true)).unwrap();
    }
    (door, id)
}

fn made(world: &World, id: axcenity_core::InstanceId, name: &str) -> Vec<(ClassName, Value)> {
    world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap())
        .filter(|part| part.name() == name)
        .map(|part| {
            (
                part.class(),
                part.property("MeshId")
                    .cloned()
                    .unwrap_or(Value::Bool(false)),
            )
        })
        .collect()
}

#[test]
fn baseboards_and_frames_take_their_strips_of_the_trim_sheet() {
    let assets = sheet_assets(1);
    let mut world = World::new();
    let (door, room) = house(&mut world);
    // Kept, as its models are forgotten when it goes.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Baseboards and the door's frame are meshes; the sheet has no crown
    // strip, so crowns stay plain parts.
    let baseboards = made(&world, room, "Baseboard");
    assert!(!baseboards.is_empty());
    for (class, mesh) in &baseboards {
        assert_eq!(*class, ClassName::MeshPart);
        let Value::String(mesh) = mesh else {
            panic!("{mesh:?}")
        };
        let model = assets.model_blocking(mesh).unwrap();
        // Its front picks the baseboard band out of the sheet: v from
        // 0.5 to 0.625, u one copy per 8 units along it.
        let uvs = &model.primitives[0].uvs;
        let (low, high) = uvs
            .iter()
            .fold((1.0f32, 0.0f32), |(l, h), uv| (l.min(uv[1]), h.max(uv[1])));
        assert!(
            (low - 0.5).abs() < 1e-4 && (high - 0.625).abs() < 1e-4,
            "{low} {high}"
        );
        assert!(model.primitives[0].material.base_color_texture.is_some());
    }
    let widest = baseboards.len();
    assert!(widest >= 4, "{widest}");
    assert!(
        made(&world, room, "Crown")
            .iter()
            .all(|(class, _)| *class == ClassName::Part)
    );
    assert!(
        made(&world, door, "Frame")
            .iter()
            .all(|(class, _)| *class == ClassName::MeshPart)
    );
}

#[test]
fn a_trim_sheet_of_another_format_is_a_problem_and_trims_stay_plain() {
    let assets = sheet_assets(2);
    let mut world = World::new();
    let (_, room) = house(&mut world);
    let problems = Generators::default().update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("format 2")),
        "{problems:?}"
    );
    assert!(
        made(&world, room, "Baseboard")
            .iter()
            .all(|(class, _)| *class == ClassName::Part)
    );
}
