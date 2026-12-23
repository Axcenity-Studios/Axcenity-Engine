//! Sketch modeling: an Extrude makes one solid from its Sketch's shapes,
//! holes and all, where the sketch is, and makes it again when anything
//! in the sketch changes.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::v3;

fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

fn sketch(world: &mut World) -> InstanceId {
    let id = world.create(ClassName::Sketch).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    id
}

fn profile(
    world: &mut World,
    sketch: InstanceId,
    shape: &str,
    set: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(ClassName::SketchProfile).unwrap();
    let item = Value::EnumItem(EnumItem {
        enum_name: "SketchShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", item).unwrap();
    for (name, value) in set {
        world.set_property(id, name, value.clone()).unwrap();
    }
    world.set_parent(id, Some(sketch)).unwrap();
    id
}

fn extrude(world: &mut World, sketch: InstanceId, distance: f64) -> InstanceId {
    let id = world.create(ClassName::Extrude).unwrap();
    world
        .set_property(id, "Distance", Value::Number(distance))
        .unwrap();
    world.set_parent(id, Some(sketch)).unwrap();
    id
}

fn body(world: &World, extrude: InstanceId) -> InstanceId {
    let children = world.get(extrude).unwrap().children();
    assert_eq!(children.len(), 1, "one Body");
    let body = children[0];
    assert_eq!(world.get(body).unwrap().class(), ClassName::MeshPart);
    body
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    v3(world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap())
}

#[test]
fn an_extrude_makes_a_plate_with_a_hole_where_its_sketch_is() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    world
        .set_property(s, "Position", Value::Vector3(Vector3::new(10.0, 2.0, 0.0)))
        .unwrap();
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(8.0, 6.0)))],
    );
    profile(&mut world, s, "Circle", &[("Radius", Value::Number(1.5))]);
    let e = extrude(&mut world, s, 2.0);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());

    let b = body(&world, e);
    assert!(axcenity_core::spline::is_generated(&world, b));
    let size = vector(&world, b, "Size");
    assert!((size - Vec3::new(8.0, 2.0, 6.0)).length() < 1e-4, "{size}");
    // It rises off the sketch: its middle is a unit above the plane.
    let at = vector(&world, b, "Position");
    assert!((at - Vec3::new(10.0, 3.0, 0.0)).length() < 1e-4, "{at}");
    let mesh_id = world.get(b).unwrap().property("MeshId").unwrap().clone();
    let model = assets.model_blocking(mesh_id.as_str().unwrap()).unwrap();
    // It collides as convex pieces round the hole, not as its hull.
    assert!(model.collision.len() >= 3, "{}", model.collision.len());
    let material = &model.primitives[0].material.name;
    assert_eq!(
        axcenity_core::Material::of_model_material(material),
        Some(axcenity_core::Material::SmoothPlastic)
    );
}

#[test]
fn changing_the_sketch_or_the_extrude_makes_the_solid_again() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let p = profile(&mut world, s, "Circle", &[("Radius", Value::Number(2.0))]);
    let e = extrude(&mut world, s, 3.0);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let first = body(&world, e);
    // Nothing changed: the same Body.
    generators.update(&mut world, &assets);
    assert_eq!(body(&world, e), first);

    world.set_property(p, "Radius", Value::Number(4.0)).unwrap();
    generators.update(&mut world, &assets);
    let wider = body(&world, e);
    assert_ne!(wider, first);
    assert!((vector(&world, wider, "Size").x - 8.0).abs() < 1e-3);

    world
        .set_property(e, "Distance", Value::Number(-5.0))
        .unwrap();
    generators.update(&mut world, &assets);
    let down = body(&world, e);
    assert!((vector(&world, down, "Size").y - 5.0).abs() < 1e-4);
    assert!(
        (vector(&world, down, "Position").y + 2.5).abs() < 1e-4,
        "below the sketch"
    );
}

#[test]
fn a_sketch_on_a_wall_extrudes_out_of_the_wall() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    // Turned so its up (local Y) points along world +Z: a sketch on a
    // wall facing +Z.
    world
        .set_property(
            s,
            "Orientation",
            Value::Vector3(Vector3::new(90.0, 0.0, 0.0)),
        )
        .unwrap();
    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(2.0, 2.0)))],
    );
    let e = extrude(&mut world, s, 1.0);
    Generators::default().update(&mut world, &assets);
    let at = vector(&world, body(&world, e), "Position");
    assert!((at - Vec3::new(0.0, 0.0, 0.5)).length() < 1e-4, "{at}");
}

#[test]
fn an_empty_sketch_makes_nothing_and_a_bad_taper_says_why() {
    let (mut world, assets) = (World::new(), assets());
    let s = sketch(&mut world);
    let e = extrude(&mut world, s, 1.0);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(world.get(e).unwrap().children().is_empty());

    profile(
        &mut world,
        s,
        "Rectangle",
        &[("Size", Value::Vector2(Vector2::new(1.0, 1.0)))],
    );
    world
        .set_property(e, "Distance", Value::Number(20.0))
        .unwrap();
    world.set_property(e, "Taper", Value::Number(45.0)).unwrap();
    let problems = generators.update(&mut world, &assets);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("inside out"), "{}", problems[0]);
}
