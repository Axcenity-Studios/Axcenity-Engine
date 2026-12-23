use super::*;
use crate::{Color3, Material};

struct Scene {
    world: World,
    set: InstanceId,
    door: InstanceId,
    wall: InstanceId,
}

fn add(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A door and a wall, a "Facade" set with options A (a red door) and B (a
/// brick wall, a blue door and the Porch layer on).
fn scene() -> Scene {
    let mut world = World::new();
    let workspace = world.workspace();
    let door = add(&mut world, ClassName::Part, "Door", workspace);
    let wall = add(&mut world, ClassName::Part, "Wall", workspace);
    let porch = add(&mut world, ClassName::Part, "Porch", workspace);
    world.add_tag(porch, "Porch").unwrap();
    let service = world.data_layer_service();
    let layer = add(&mut world, ClassName::DataLayer, "Porch", service);
    world
        .set_property(layer, "ActiveOnStart", Value::Bool(false))
        .unwrap();
    let set = add(&mut world, ClassName::VariantSet, "Facade", service);
    let a = add(&mut world, ClassName::Variant, "A", set);
    let b = add(&mut world, ClassName::Variant, "B", set);
    world
        .set_property(b, "ShowLayers", Value::String("Porch".into()))
        .unwrap();
    let override_of = |world: &mut World, variant, target, property: &str, value: Value| {
        let id = add(world, ClassName::VariantOverride, property, variant);
        world
            .set_property(id, "Target", Value::Instance(Some(target)))
            .unwrap();
        world
            .set_property(id, "Property", Value::String(property.into()))
            .unwrap();
        world.set_attribute(id, VALUE, Some(value)).unwrap();
    };
    override_of(
        &mut world,
        a,
        door,
        "Color",
        Value::Color3(Color3::new(1.0, 0.0, 0.0)),
    );
    override_of(
        &mut world,
        b,
        door,
        "Color",
        Value::Color3(Color3::new(0.0, 0.0, 1.0)),
    );
    override_of(
        &mut world,
        b,
        wall,
        "Material",
        Value::Material(Material::Brick),
    );
    Scene {
        world,
        set,
        door,
        wall,
    }
}

fn property(world: &World, id: InstanceId, name: &str) -> Value {
    world.get(id).unwrap().property(name).unwrap().clone()
}

#[test]
fn switching_between_variants_and_back_restores_everything() {
    let Scene {
        mut world,
        set,
        door,
        wall,
    } = scene();
    let (door_was, wall_was) = (
        property(&world, door, "Color"),
        property(&world, wall, "Material"),
    );
    assert!(activate(&mut world, set, Some("B"), Layers::Editing).unwrap());
    assert_eq!(
        property(&world, door, "Color"),
        Value::Color3(Color3::new(0.0, 0.0, 1.0))
    );
    assert_eq!(
        property(&world, wall, "Material"),
        Value::Material(Material::Brick)
    );
    let porch = data_layers::layer(&world, "Porch").unwrap();
    assert_eq!(property(&world, porch, "ActiveOnStart"), Value::Bool(true));
    assert_eq!(
        property(&world, set, "ActiveVariant"),
        Value::String("B".into())
    );

    // A sets only the door: the wall goes back to what it was before B.
    activate(&mut world, set, Some("A"), Layers::Editing).unwrap();
    assert_eq!(
        property(&world, door, "Color"),
        Value::Color3(Color3::new(1.0, 0.0, 0.0))
    );
    assert_eq!(property(&world, wall, "Material"), wall_was);
    assert_eq!(property(&world, porch, "ActiveOnStart"), Value::Bool(false));

    // None: everything as it started, and nothing left to put back.
    activate(&mut world, set, None, Layers::Editing).unwrap();
    assert_eq!(property(&world, door, "Color"), door_was);
    assert_eq!(property(&world, wall, "Material"), wall_was);
    assert!(
        world
            .all_where(|class| class == ClassName::VariantOverride)
            .all(|id| world.get(id).unwrap().attribute(BASE).is_none())
    );
    assert!(!activate(&mut world, set, None, Layers::Editing).unwrap());
    assert_eq!(
        activate(&mut world, set, Some("C"), Layers::Editing),
        Err(VariantError::NoSuchVariant("C".into()))
    );
}

#[test]
fn in_a_running_game_a_variant_switches_its_layers_on_and_off() {
    let Scene { mut world, set, .. } = scene();
    data_layers::start(&mut world);
    let porch = world.find_first_child(world.workspace(), "Porch");
    assert!(porch.is_none(), "the Porch layer starts off");
    activate(&mut world, set, Some("B"), Layers::Running).unwrap();
    assert!(world.find_first_child(world.workspace(), "Porch").is_some());
    activate(&mut world, set, Some("A"), Layers::Running).unwrap();
    assert!(world.find_first_child(world.workspace(), "Porch").is_none());
}

#[test]
fn recording_a_change_while_a_variant_is_active_adds_an_override_that_comes_off_again() {
    let Scene {
        mut world,
        set,
        wall,
        ..
    } = scene();
    activate(&mut world, set, Some("A"), Layers::Editing).unwrap();
    let a = active(&world, set).unwrap();
    let before = property(&world, wall, "Transparency");
    world
        .set_property(wall, "Transparency", Value::Number(0.5))
        .unwrap();
    let id = record(
        &mut world,
        a,
        wall,
        "Transparency",
        &before,
        Value::Number(0.5),
    )
    .unwrap();
    // A second change keeps the first one's Base.
    world
        .set_property(wall, "Transparency", Value::Number(0.8))
        .unwrap();
    assert_eq!(
        record(
            &mut world,
            a,
            wall,
            "Transparency",
            &Value::Number(0.5),
            Value::Number(0.8)
        ),
        Some(id)
    );
    activate(&mut world, set, None, Layers::Editing).unwrap();
    assert_eq!(property(&world, wall, "Transparency"), before);
    activate(&mut world, set, Some("A"), Layers::Editing).unwrap();
    assert_eq!(property(&world, wall, "Transparency"), Value::Number(0.8));
}
