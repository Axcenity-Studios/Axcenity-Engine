//! The built-in city bus's doors and kneel, worked by its own script
//! (`BusControls`) from the Model's attributes, through the Mechanisms in
//! its door leaves.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::vehicles;

use crate::script_runtime;

const FRAME: f64 = 1.0 / 60.0;

fn named(world: &World, model: InstanceId, name: &str) -> InstanceId {
    world
        .descendants_iter(model)
        .find(|&id| world.get(id).is_some_and(|i| i.name() == name))
        .unwrap_or_else(|| panic!("no {name}"))
}

fn property(world: &World, id: InstanceId, name: &str) -> Value {
    world.get(id).unwrap().property(name).cloned().unwrap()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    property(world, id, "Position").as_vector3().unwrap()
}

#[test]
fn the_buses_doors_swing_out_and_back_and_it_kneels_from_its_attributes() {
    let vehicle = vehicles::make("City Bus").unwrap();
    let mut world = World::new();
    let model = vehicles::place::build(
        &mut world,
        &vehicle,
        "assets/vehicles/City Bus",
        Vector3::new(0.0, 0.0, 0.0),
    );
    world.set_parent(model, Some(world.workspace())).unwrap();
    // Anchored for the test, as a bus a line poses is: no physics here.
    let body = named(&world, model, "Body");
    world
        .set_property(body, "Anchored", Value::Bool(true))
        .unwrap();
    let mut runtime = script_runtime();
    let script = named(&world, model, "BusControls");
    let source = vehicle.scripts[0].source;
    runtime.start_script(&mut world, script, "BusControls.server.lua", source);
    runtime.fire_changes(&mut world);
    let errors: Vec<_> = runtime.take_output().into_iter().map(|l| l.text).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let leaves = [
        "FrontDoorFore",
        "FrontDoorAft",
        "RearDoorFore",
        "RearDoorAft",
    ];
    let shut: Vec<Vector3> = leaves
        .iter()
        .map(|name| position(&world, named(&world, model, name)))
        .collect();
    let steps = |runtime: &mut axcenity_script::ScriptRuntime, world: &mut World, seconds: f64| {
        for _ in 0..(seconds / FRAME).round() as usize {
            runtime.step(world, FRAME);
        }
    };
    steps(&mut runtime, &mut world, 0.2);
    world
        .set_attribute(model, "DoorsOpen", Some(Value::String("Front".into())))
        .unwrap();
    steps(&mut runtime, &mut world, 1.0);
    let half = position(&world, named(&world, model, "FrontDoorFore"));
    assert!(half.x > shut[0].x + 0.3, "not opening at 1 s: {half:?}");
    // The opening doorway's stop is off, so people can walk through; the
    // shut one's is on.
    let collides = |world: &World, name: &str| {
        property(world, named(world, model, name), "CanCollide") == Value::Bool(true)
    };
    assert!(!collides(&world, "FrontDoorway") && collides(&world, "RearDoorway"));
    steps(&mut runtime, &mut world, 1.2);
    for (k, name) in leaves.iter().enumerate() {
        let leaf = named(&world, model, name);
        let mechanism = world.get(leaf).unwrap().children()[0];
        let openness = property(&world, mechanism, "Openness").as_number().unwrap();
        let at = position(&world, leaf);
        if k < 2 {
            // Swung out (+X, the kerb side) to stand off the bus.
            assert!(openness > 0.999, "{name} {openness}");
            assert!(at.x > shut[k].x + 0.6, "{name} {at:?} from {:?}", shut[k]);
        } else {
            assert_eq!(openness, 0.0, "{name}");
            assert_eq!(at, shut[k], "{name}");
        }
    }
    world
        .set_attribute(model, "DoorsOpen", Some(Value::String("None".into())))
        .unwrap();
    steps(&mut runtime, &mut world, 2.0);
    let back = position(&world, named(&world, model, "FrontDoorFore"));
    assert!((back.x - shut[0].x).abs() < 1e-3 && (back.z - shut[0].z).abs() < 1e-3);
    assert!(
        collides(&world, "FrontDoorway"),
        "the shut doorway stays open"
    );
    // Kneeling raises the front kerb-side wheel on the body over two
    // seconds, so on its spring the body comes down there.
    let wheel = world
        .get(body)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| {
            let i = world.get(c).unwrap();
            i.class() == ClassName::VehicleWheel && i.name() == "FrontRight"
        })
        .unwrap();
    let level = position(&world, wheel);
    world
        .set_attribute(model, "Kneel", Some(Value::Bool(true)))
        .unwrap();
    steps(&mut runtime, &mut world, 2.2);
    let down = position(&world, wheel);
    let drop = (vehicles::bus::KNEEL_DROP / 0.35) as f32;
    assert!(
        (down.y - level.y - drop).abs() < 1e-3,
        "{level:?} -> {down:?}"
    );
    world
        .set_attribute(model, "Kneel", Some(Value::Bool(false)))
        .unwrap();
    steps(&mut runtime, &mut world, 2.2);
    let up = position(&world, wheel);
    assert!((up.y - level.y).abs() < 1e-3, "{up:?}");
    let errors: Vec<_> = runtime.take_output().into_iter().map(|l| l.text).collect();
    assert!(errors.is_empty(), "{errors:?}");
}
