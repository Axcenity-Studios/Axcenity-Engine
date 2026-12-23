//! A Sketch's script methods: draw shapes, extrude them, and turn sketch
//! points into world positions and back.

use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;

#[test]
fn a_script_draws_a_plate_with_a_hole_and_extrudes_it() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let sketch = world.create(ClassName::Sketch).unwrap();
    world.set_name(sketch, "Plate").unwrap();
    world
        .set_property(
            sketch,
            "Position",
            Value::Vector3(Vector3::new(10.0, 2.0, 0.0)),
        )
        .unwrap();
    world.set_parent(sketch, Some(world.workspace())).unwrap();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local plate = world.Plate
        local outline = plate:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6), 1)
        assert(outline.Shape == Enum.SketchShape.Rectangle and outline.CornerRadius == 1, "rect")
        local hole = plate:AddCircle(Vector2.new(0, 0), 1.5)
        assert(hole.Radius == 1.5, "circle")
        plate:AddPolygon(Vector2.new(20, 0), 2, 6)
        plate:AddSlot(Vector2.new(0, 10), 6, 2)
        local path = plate:AddPath({ Vector2.new(30, 0), Vector2.new(34, 0), Vector2.new(32, 3) })
        assert(#path:GetChildren() == 3 and path.Point2.Position == Vector2.new(34, 0), "path")
        local ok, why = pcall(plate.AddPolygon, plate, Vector2.new(0, 0), 2, 2)
        assert(not ok and string.find(tostring(why), "3 to 64"), tostring(why))
        local solid = plate:Extrude(3)
        assert(solid.ClassName == "Extrude" and solid.Distance == 3 and solid.Parent == plate, "extrude")
        local at = plate:ToWorld(Vector2.new(1, 2), 3)
        assert((at - Vector3.new(11, 5, 2)).Magnitude < 1e-4, tostring(at))
        assert((plate:ToPlane(at) - Vector2.new(1, 2)).Magnitude < 1e-4, "back")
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

#[test]
fn a_script_drills_holes_and_sets_an_extrude_to_cut() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let sketch = world.create(ClassName::Sketch).unwrap();
    world.set_name(sketch, "Plate").unwrap();
    world.set_parent(sketch, Some(world.workspace())).unwrap();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local plate = world.Plate
        plate:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6))
        plate:Extrude(-1)
        local hole = plate:AddHole(Vector2.new(2, 1), 0.5, 1.5)
        assert(hole.ClassName == "SketchHole" and hole.Parent == plate, "hole")
        assert(hole.Position == Vector2.new(2, 1) and hole.Diameter == 0.5 and hole.Depth == 1.5, "sizes")
        assert(hole.HoleType == Enum.SketchHoleType.Simple, "simple")
        hole.HoleType = Enum.SketchHoleType.Counterbore
        assert(hole.HoleType == Enum.SketchHoleType.Counterbore, "counterbore")
        local second = plate:AddHole(Vector2.new(-2, 1), 0.5, 1.5)
        assert(second.Name ~= hole.Name, "own names")
        local ok, why = pcall(plate.AddHole, plate, Vector2.new(0, 0), 0, 1)
        assert(not ok and string.find(tostring(why), "diameter"), tostring(why))
        local cut = plate:Extrude(-0.5)
        assert(cut.Operation == Enum.ExtrudeOperation.NewBody, "new body")
        cut.Operation = Enum.ExtrudeOperation.Cut
        assert(cut.Operation == Enum.ExtrudeOperation.Cut, "cut")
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

#[test]
fn a_script_draws_a_moulding_and_sweeps_it_along_a_spline() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local path = Instance.new("Spline")
        path.Name = "Rail"
        path.Parent = world
        local rail = Instance.new("Sketch")
        rail.Parent = world
        local profile = rail:AddMoulding("Gutter", Vector2.new(0, 1))
        assert(profile.ClassName == "SketchProfile" and profile.Shape == Enum.SketchShape.Path, "path")
        assert(profile.Name == "Gutter" and #profile:GetChildren() == 6, "points")
        assert(profile.Point1.TangentMode == Enum.SplineTangentMode.Free, "curved")
        assert(profile.Point1.Position == Vector2.new(0, 1), "offset")
        local ok, why = pcall(rail.AddMoulding, rail, "Banister")
        assert(not ok and string.find(tostring(why), "HandrailRound"), tostring(why))
        local sweep = rail:Sweep(path)
        assert(sweep.ClassName == "Sweep" and sweep.Path == path and sweep.Parent == rail, "sweep")
        assert(sweep.Joins == Enum.SweepJoins.Mitre, "mitre")
        sweep.Joins = Enum.SweepJoins.Round
        local ok2, why2 = pcall(rail.Sweep, rail, rail)
        assert(not ok2 and string.find(tostring(why2), "Spline"), tostring(why2))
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

#[test]
fn a_script_revolves_a_sketch_and_lofts_it_to_another() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local column = Instance.new("Sketch")
        column.Parent = world
        local turned = column:Revolve()
        assert(turned.ClassName == "Revolve" and turned.Axis == Enum.RevolveAxis.Y and turned.Angle == 360, "revolve")
        local half = column:Revolve("X", 180)
        assert(half.Axis == Enum.RevolveAxis.X and half.Angle == 180 and half.Name ~= turned.Name, "half")
        local ok, why = pcall(column.Revolve, column, "Z")
        assert(not ok and string.find(tostring(why), "X"), tostring(why))
        local top = Instance.new("Sketch")
        top.Parent = world
        local loft = column:Loft(top)
        assert(loft.ClassName == "Loft" and loft.To == top, "loft")
        local ok2, why2 = pcall(column.Loft, column, column)
        assert(not ok2 and string.find(tostring(why2), "another Sketch"), tostring(why2))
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

#[test]
fn a_script_rounds_hollows_and_patterns_a_sketchs_solid() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local tray = Instance.new("Sketch")
        tray.Parent = world
        tray:AddRectangle(Vector2.new(0, 0), Vector2.new(4, 4))
        local solid = tray:Extrude(2)
        assert(solid.Edges == Enum.ExtrudeEdges.Sharp and solid.ShellThickness == 0, "defaults")
        solid.Edges = Enum.ExtrudeEdges.Fillet
        solid.EdgeSize = 0.5
        solid.EdgesOn = Enum.ExtrudeEdgeEnds.Bottom
        solid.ShellThickness = 0.25
        solid.ShellOpen = Enum.ShellOpen.Top
        solid.Pattern = Enum.SketchPattern.Grid
        solid.PatternCount = 2
        solid.PatternRows = 3
        solid.PatternSpacing = Vector2.new(6, 6)
        assert(solid.Pattern == Enum.SketchPattern.Grid and solid.PatternRows == 3, "pattern")
        local path = tray:AddPath({ Vector2.new(10, 0), Vector2.new(14, 0), Vector2.new(12, 3) })
        path.Point2.CornerRadius = 0.5
        assert(path.Point2.CornerRadius == 0.5, "corner")
        local hole = tray:AddHole(Vector2.new(1, 1), 0.5, 1)
        hole.Pattern = Enum.SketchPattern.Circle
        hole.PatternCount = 4
        assert(hole.PatternAngle == 360, "hole pattern")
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

#[test]
fn a_script_sets_parameters_formulas_and_constraints() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let source = r#"
        local box = Instance.new("Sketch")
        box.Parent = world
        box:SetAttribute("Width", 8)
        local outline = box:AddRectangle(Vector2.new(0, 0), Vector2.new(1, 1))
        outline.Formulas = "Size.X = Width\nSize.Y = Width / 2"
        local solid = box:Extrude(1)
        solid.Formulas = "Distance = Width / 4"
        assert(string.find(solid.Formulas, "Width / 4"), "formulas")
        local path = box:AddPath({ Vector2.new(10, 0), Vector2.new(14, 0), Vector2.new(12, 3) })
        path.Point1.Lock = Enum.SketchLock.Horizontal
        path.Point1.Length = 5
        path.Point1.Fixed = true
        assert(path.Point1.Lock == Enum.SketchLock.Horizontal and path.Point1.Length == 5 and path.Point1.Fixed, "constraints")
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
