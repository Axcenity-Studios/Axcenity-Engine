//! A FloorPlan's script methods: build a house from code, find the room a
//! point is in, and turn plan points into world positions and back.

use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;

#[test]
fn a_script_builds_a_house_and_finds_its_rooms() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(plan, "House").unwrap();
    world
        .set_property(
            plan,
            "Position",
            Value::Vector3(Vector3::new(100.0, 2.0, 0.0)),
        )
        .unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local house = world.House
        local walls = house:AddWalls({
            Vector2.new(0, 0), Vector2.new(20, 0), Vector2.new(20, 10), Vector2.new(0, 10),
        }, true)
        assert(#walls == 4 and walls[4].End == Vector2.new(0, 0), "walls")
        local door = house:AddOpening(walls[1], "French Doors", 10)
        assert(door.Leaves == 2 and door.Glazed and door.Wall == walls[1], "door")
        local ok, why = pcall(house.AddOpening, house, walls[1], "Garage", 5)
        assert(not ok and string.find(tostring(why), "French Doors"), tostring(why))
        local room = Instance.new("PlanRoom")
        room.Point = Vector2.new(5, 5)
        room.Parent = house
        assert(house:FindRoom(Vector2.new(15, 2)) == room, "inside")
        assert(house:FindRoom(Vector2.new(30, 2)) == nil, "outside")
        local at = house:ToWorld(Vector2.new(15, 2), 3)
        assert((at - Vector3.new(115, 5, 2)).Magnitude < 1e-4, tostring(at))
        assert((house:ToPlan(at) - Vector2.new(15, 2)).Magnitude < 1e-4, "back")
        print("ok")
    "#;
    runtime.start_script(&mut world, script, "scripts/test.server.lua", source);
    let output: Vec<String> = runtime
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(output, ["ok"]);
}
