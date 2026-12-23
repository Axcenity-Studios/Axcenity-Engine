//! VariantSet:Activate and GetActive from a script.

use axcenity_core::{ClassName, Color3, InstanceId, Value, World};

use crate::ScriptRuntime;

fn add(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

#[test]
fn a_script_switches_variants_and_back() {
    let mut world = World::new();
    let workspace = world.workspace();
    let door = add(&mut world, ClassName::Part, "Door", workspace);
    let was = world.get(door).unwrap().property("Color").cloned().unwrap();
    let service = world.data_layer_service();
    let set = add(&mut world, ClassName::VariantSet, "Facade", service);
    let b = add(&mut world, ClassName::Variant, "Option B", set);
    let red = add(&mut world, ClassName::VariantOverride, "Door Color", b);
    world
        .set_property(red, "Target", Value::Instance(Some(door)))
        .unwrap();
    world
        .set_property(red, "Property", Value::String("Color".into()))
        .unwrap();
    world
        .set_attribute(
            red,
            "Value",
            Some(Value::Color3(Color3::new(1.0, 0.0, 0.0))),
        )
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/Variants.server.lua",
        r#"local facade = game:GetService("DataLayerService").Facade
print(facade:GetActive())
facade:Activate("Option B")
print(facade:GetActive().Name, facade.ActiveVariant)
local ok, why = pcall(function() facade:Activate("Option C") end)
print(ok, string.find(why, "no Variant named") ~= nil)
ok = pcall(function() facade.ActiveVariant = "x" end)
print(ok)"#,
    );
    runtime.step(&mut world, 1.0 / 60.0);
    let lines: Vec<String> = runtime
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(lines, ["nil", "Option B\tOption B", "false\ttrue", "false"]);
    assert_eq!(
        world.get(door).unwrap().property("Color"),
        Some(&Value::Color3(Color3::new(1.0, 0.0, 0.0)))
    );
    runtime.start_script(
        &mut world,
        script,
        "scripts/Variants.server.lua",
        r#"game:GetService("DataLayerService").Facade:Activate(nil)"#,
    );
    runtime.step(&mut world, 1.0 / 60.0);
    assert_eq!(world.get(door).unwrap().property("Color"), Some(&was));
}
