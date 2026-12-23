//! A SurfacePaint's script methods: paint a layer round a point, fill and
//! clear, and read how much of a layer is where.

use axcenity_core::surface_paint::PaintMask;
use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;

#[test]
fn a_script_paints_a_wall_and_reads_the_paint_back() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let wall = world.create(ClassName::Part).unwrap();
    world.set_name(wall, "Wall").unwrap();
    let set = |world: &mut World, key, value| world.set_property(wall, key, value).unwrap();
    set(
        &mut world,
        "Position",
        Value::Vector3(Vector3::new(10.0, 2.0, 0.0)),
    );
    set(
        &mut world,
        "Size",
        Value::Vector3(Vector3::new(8.0, 4.0, 0.5)),
    );
    // Turned a quarter round Y: its front (+Z in its frame) faces +X.
    set(
        &mut world,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
    );
    world.set_parent(wall, Some(world.workspace())).unwrap();
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    world.set_parent(paint, Some(wall)).unwrap();
    for name in ["Moss", "Plaster"] {
        let layer = world.create(ClassName::PaintLayer).unwrap();
        world.set_name(layer, name.to_owned()).unwrap();
        world.set_parent(layer, Some(paint)).unwrap();
    }
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local paint = world.Wall.SurfacePaint
        local front = Vector3.new(10.25, 2, 0)
        assert(paint:GetPaintAt(front, 0) == 1, "all its own look at first")
        assert(paint:PaintAt(front, 1, paint.Moss), "painted")
        assert(paint:GetPaintAt(front, paint.Moss) > 0.9, "moss in the middle")
        assert(paint:GetPaintAt(front + Vector3.new(0, 0, 3), 1) == 0, "none far off")
        -- The back of the wall faces the other way and isn't painted.
        assert(paint:GetPaintAt(Vector3.new(9.75, 2, 0), 1) == 0, "not through the wall")
        -- Layer 0 brings its own look back.
        paint:PaintAt(front, 1, 0)
        assert(paint:GetPaintAt(front, 0) > 0.9, "own look back")
        assert(paint:Fill(2), "filled")
        assert(paint:GetPaintAt(Vector3.new(9.75, 3.5, 3.5), 2) == 1, "plaster everywhere")
        assert(paint:Clear(), "cleared")
        assert(paint:GetPaintAt(front, 0) == 1, "nothing left")
        local ok, why = pcall(paint.PaintAt, paint, front, 1, 3)
        assert(not ok and string.find(tostring(why), "2 PaintLayer"), tostring(why))
        paint:PaintAt(front, 0.5, paint.Plaster, 0.5)
        print("ok")
    "#;
    runtime.start_script(&mut world, script, "scripts/test.server.lua", source);
    let output: Vec<String> = runtime
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(output, ["ok"]);
    // What it painted last is kept in its Data, half plaster.
    let data = world
        .get(paint)
        .unwrap()
        .property("Data")
        .and_then(Value::as_str)
        .unwrap();
    let mask = PaintMask::decode(data, 16.0).unwrap();
    let shares = mask.shares_at([0.0, 0.0, 0.25], [0.0, 0.0, 1.0]);
    assert!((shares[2] - 0.5).abs() < 0.05, "{shares:?}");
}

#[test]
fn a_script_paints_a_floor_plan_wall_along_it() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(plan, "House").unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::PlanWall).unwrap();
    world.set_name(wall, "Wall").unwrap();
    for (name, x) in [("Start", 0.0), ("End", 12.0)] {
        world
            .set_property(
                wall,
                name,
                Value::Vector2(axcenity_core::Vector2::new(x, 0.0)),
            )
            .unwrap();
    }
    world.set_parent(wall, Some(plan)).unwrap();
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    world.set_parent(paint, Some(wall)).unwrap();
    let layer = world.create(ClassName::PaintLayer).unwrap();
    world.set_name(layer, "Moss").unwrap();
    world.set_parent(layer, Some(paint)).unwrap();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    // The wall runs along +X; its faces are half its thickness off Z = 0.
    let source = r#"
        local paint = world.House.Wall.SurfacePaint
        local face = Vector3.new(9, 3, 0.5)
        assert(paint:PaintAt(face, 1, paint.Moss), "painted")
        assert(paint:GetPaintAt(face, paint.Moss) > 0.9, "moss there")
        assert(paint:GetPaintAt(Vector3.new(2, 3, 0.5), 1) == 0, "none far along it")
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
