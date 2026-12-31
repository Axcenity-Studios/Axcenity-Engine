use std::sync::Arc;

use axcenity_assets::{Assets, Model, ModelMaterial, Primitive};
use axcenity_core::{ClassName, Value, Vector3, World};
use glam::Vec3;

use super::Surfaces;

fn v(x: f32, y: f32, z: f32) -> Value {
    Value::Vector3(Vector3::new(x, y, z))
}

/// An anchored part of `class` centred at `y`, `wide` across and `thick`.
fn slab(world: &mut World, class: ClassName, y: f32, wide: f32, thick: f32, mesh: Option<&str>) {
    let id = world.create(class).unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    world.set_property(id, "Position", v(0.0, y, 0.0)).unwrap();
    world
        .set_property(id, "Size", v(wide, thick, wide))
        .unwrap();
    if let Some(mesh) = mesh {
        world
            .set_property(id, "MeshId", Value::String(mesh.to_owned()))
            .unwrap();
    }
    world.set_parent(id, Some(world.workspace())).unwrap();
}

/// A box model in `material`, the whole of the part it's on.
fn box_model(material: ModelMaterial) -> Model {
    let mut positions = Vec::new();
    for i in 0..8 {
        positions.push([
            if i & 1 == 0 { -0.5 } else { 0.5 },
            if i & 2 == 0 { -0.5 } else { 0.5 },
            if i & 4 == 0 { -0.5 } else { 0.5 },
        ]);
    }
    let normals = vec![[0.0, 1.0, 0.0]; 8];
    let uvs = vec![[0.0, 0.0]; 8];
    // Its top and bottom faces are enough for a ray straight down.
    let indices = vec![2, 3, 7, 2, 7, 6, 0, 1, 5, 0, 5, 4];
    let primitive = Primitive::new(positions, normals, uvs, indices, material);
    Model::from_objects(vec![("Box".to_owned(), vec![primitive])]).unwrap()
}

#[test]
fn a_ray_down_passes_through_leaves_and_starts_where_asked() {
    let assets = Assets::new(std::env::temp_dir());
    let leaves = ModelMaterial {
        flutter: 0.1,
        ..ModelMaterial::default()
    };
    let _: Arc<Model> = assets.insert(":test/crown.glb", box_model(leaves));
    let _: Arc<Model> = assets.insert(":test/bough.glb", box_model(ModelMaterial::default()));
    let mut world = World::new();
    // The ground's top at 0, a leafy crown at 5 to 7, a bare bough at 9.
    slab(&mut world, ClassName::Part, -0.5, 40.0, 1.0, None);
    slab(
        &mut world,
        ClassName::MeshPart,
        6.0,
        10.0,
        2.0,
        Some(":test/crown.glb"),
    );
    slab(
        &mut world,
        ClassName::MeshPart,
        9.0,
        10.0,
        0.5,
        Some(":test/bough.glb"),
    );
    let surfaces = Surfaces::of(&world, &assets);
    let height = |hit: Option<(Vec3, Vec3)>| hit.map(|(at, _)| at.y);
    // From high up: the crown is passed through, the bough is met.
    let from_high = height(surfaces.below(Vec3::ZERO)).unwrap();
    assert!((from_high - 9.25).abs() < 0.01, "{from_high}");
    // From under the bough: the ground, not the crown.
    let from_low = height(surfaces.below_within(Vec3::ZERO, 8.0)).unwrap();
    assert!(from_low.abs() < 0.01, "{from_low}");
}
