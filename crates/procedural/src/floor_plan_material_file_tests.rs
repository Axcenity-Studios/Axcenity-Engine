//! Architectural materials on a plan's own pieces: its trims
//! (`TrimMaterialVariant`) and a door's leaves (`LeafMaterialVariant`)
//! drawn with a material file, white so it shows as pictured, its grain
//! up the upright pieces and along the ones lying across.

use axcenity_core::{InstanceId, Value, World};

use crate::floor_plan_tests::{floor_plan, make, opening, room, square};

const OAK: &str = "assets/materials/architecture/Stained oak.material.json";
const WALNUT: &str = "assets/materials/architecture/Dark walnut.material.json";

/// Every part under `id` named `name`: its MaterialVariant, Color and
/// TextureRotation.
fn pieces(world: &World, id: InstanceId, name: &str) -> Vec<(String, [f32; 3], f64)> {
    world
        .descendants(id)
        .into_iter()
        .map(|id| world.get(id).unwrap())
        .filter(|part| part.name() == name)
        .map(|part| {
            let variant = match part.property("MaterialVariant") {
                Some(Value::String(path)) => path.clone(),
                _ => String::new(),
            };
            let color = part
                .property("Color")
                .and_then(Value::as_color3)
                .map_or([0.0; 3], |c| [c.r, c.g, c.b]);
            let turn = part
                .property("TextureRotation")
                .and_then(Value::as_number)
                .unwrap_or(0.0);
            (variant, color, turn)
        })
        .collect()
}

#[test]
fn a_plans_trims_and_a_doors_leaves_take_material_files_with_the_grain_along_them() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [
        ("Sill", Value::Number(0.0)),
        ("Height", Value::Number(7.5)),
        ("Offset", Value::Number(10.0)),
        ("LeafMaterialVariant", Value::String(WALNUT.into())),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    let kitchen = room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(kitchen, "Baseboard", Value::Bool(true))
        .unwrap();
    world
        .set_property(plan, "TrimMaterialVariant", Value::String(OAK.into()))
        .unwrap();
    make(&mut world);

    let white = [1.0, 1.0, 1.0];
    // Two jambs standing up, the head lying across over them.
    let frames = pieces(&world, door, "Frame");
    assert_eq!(frames.len(), 3, "{frames:?}");
    assert!(
        frames.iter().all(|(v, c, _)| v == OAK && *c == white),
        "{frames:?}"
    );
    let mut turns: Vec<f64> = frames.iter().map(|(.., t)| *t).collect();
    turns.sort_by(f64::total_cmp);
    assert_eq!(turns, [0.0, 0.0, 90.0]);
    let leaves = pieces(&world, door, "Leaf");
    assert!(!leaves.is_empty());
    assert!(
        leaves.iter().all(|(v, c, _)| v == WALNUT && *c == white),
        "{leaves:?}"
    );
    let baseboards = pieces(&world, plan, "Baseboard");
    assert!(!baseboards.is_empty());
    assert!(baseboards.iter().all(|(v, ..)| v == OAK), "{baseboards:?}");

    // Taken away, they're painted again.
    world
        .set_property(plan, "TrimMaterialVariant", Value::String(String::new()))
        .unwrap();
    make(&mut world);
    assert!(
        pieces(&world, door, "Frame")
            .iter()
            .all(|(v, ..)| v.is_empty())
    );
}

#[test]
fn a_swept_baseboard_in_a_material_file_runs_its_maps_up_along_the_wall() {
    // A file's grain runs up its maps (v): along a swept moulding, v must
    // change along the wall and u only round its profile.
    let spans = |variant: &str| {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let kitchen = room(&mut world, plan, (10.0, 10.0));
        world
            .set_property(kitchen, "Baseboard", Value::Bool(true))
            .unwrap();
        world
            .set_property(plan, "TrimMaterialVariant", Value::String(variant.into()))
            .unwrap();
        let assets = crate::floor_plan_tests::assets();
        let mut generators = crate::Generators::default();
        assert!(generators.update(&mut world, &assets).is_empty());
        let board = world
            .descendants(plan)
            .into_iter()
            .find(|&id| {
                let part = world.get(id).unwrap();
                part.name() == "Baseboard" && part.property("MeshId").is_some()
            })
            .expect("a swept baseboard");
        let Some(Value::String(mesh)) = world.get(board).unwrap().property("MeshId").cloned()
        else {
            unreachable!()
        };
        let model = assets.model_blocking(&mesh).unwrap();
        let uvs = &model.primitives[0].uvs;
        let span = |k: usize| {
            let (lo, hi) = uvs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), uv| {
                (lo.min(uv[k]), hi.max(uv[k]))
            });
            hi - lo
        };
        (span(0), span(1))
    };
    let (u, v) = spans(OAK);
    assert!(v > 4.0 * u, "the grain runs along: u {u}, v {v}");
    // Painted, the sweep keeps its own way round.
    let (u, v) = spans("");
    assert!(u > 4.0 * v, "u {u}, v {v}");
}
