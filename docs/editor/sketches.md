# Sketches

Fusion 360 style modeling in the Scene view (Paul's 2026-12-23 ask: Bezier curves, holes and CAD modeling; stage 1 of 5 is sketches and Extrude). A sketch is a flat plane with 2D shapes on it; an Extrude pushes its closed shapes into a solid, and a shape inside another is a hole. Everything stays editable until Bake. Profile kernel (outlines, holes, extrusion, collision pieces): `mesh_edit/src/profile.rs`; generator: `procedural/src/sketch.rs`; script methods: `script/src/sketch.rs`; viewport tools: `editor/src/viewport/sketch.rs`; edits, New Sketch, the panel and Bake: `editor/src/app/sketches.rs`.

## The data

- A **Sketch** is the plane: `Position` (its origin) and `Orientation` (degrees, as a Part's). At (0, 0, 0) it lies flat, sketch X along world X and sketch Y along world Z (as a FloorPlan's), and its up (where Extrudes rise) is world Y. Everything in it is in units on the plane from `Position`.
- A **SketchProfile** is one closed shape: `Shape` (`SketchShape`) Rectangle (`Center`, `Size`, `CornerRadius`, `Rotation`), Circle (`Center`, `Radius`), Polygon (`Center`, `Radius` to a corner, `Sides` 3 to 64, `Rotation`), Slot (`Center`, `Size` = length end to end and width, `Rotation`) or Path.
- A **SketchPoint** inside a Path profile is one corner, in order, the path closing back to the first: `Position`, `TangentMode` (`SplineTangentMode`: Linear sharp, Auto smooth, Free a Bezier through `InTangent` and `OutTangent`, both relative to `Position`). Curves are flattened within `profile::TOLERANCE` (0.01 units).
- An **Extrude** is a generator (`core::spline::is_generator`): `Distance` (4; negative goes below), `Direction` (`ExtrudeDirection` OneSide from `StartOffset`, or Symmetric, half each side), `Taper` (degrees the sides lean in; out when negative), `Material`, `Color`, `MaterialVariant`, `TileSize` (units per texture repeat), `CanCollide`, `CastShadow`. It makes one anchored MeshPart named Body, its model `:runtime/sketch<N>.glb`, made again on every device whenever the sketch changes and never saved. A sketch may hold several Extrudes of the same shapes.

## How solids are made

- Holes: every profile's outline is arranged by nesting depth (`profile::arrange`): even depth is an outline, odd a hole, so a shape inside a hole is an island again. Overlapping (crossing) shapes aren't merged; draw one Path instead.
- The caps are ear clipped with their holes (`fill::fill`); the sides are walls between the bottom and top loops, smooth across bends under 40° and sharp past that. A taper offsets the top loop inward (mitred); one that turns the shape inside out is refused with a warning in Output ("The Extrude `name` can't be made: …"). A sketch with no closed shape makes nothing, silently.
- UVs are in units over `TileSize`, so built-in material textures look as on a Part: the model's material is named `:built-in/<Material>` (`Material::model_material_name`) and the scene applies the built-in look (`scene/src/draw_list.rs`).
- Collision: the caps are split into convex pieces (Hertel–Mehlhorn), each extruded into a convex hull, so holes stay open for physics.

## In the editor

- **New Sketch**: the Shape tab's Sketch group (also Insert ▸ Sketch and the command palette). The next click places a sketch on a part's face (its plane lined up with the part's axes, its origin at the face's middle) or on the ground (Y = 0, snapped to the grid). Escape or Cancel stops.
- The **Sketch panel** shows over the Scene view while a sketch, a profile, a point or an Extrude (or its Body) is selected: tools Select, Line, Rectangle, Circle, Polygon, Slot; Grid (points snap to it; Shift for none; Line also snaps to its first point); Sides for Polygon, Width for Slot; Look at (the camera faces the plane); Finish (selects the Extrude, so clicks select parts again).
- **Line** clicks point after point; dragging as you click pulls Bezier handles (a Free point). Clicking the first point, a double click or Enter closes it; Escape drops it. **Rectangle** drags corner to corner, **Circle** and **Polygon** from the middle out, **Slot** from one end's middle to the other's. **Select** drags a point, a Bezier handle or a shape's middle.
- The first shape on a sketch comes with an Extrude in the same undo step, so a solid shows at once; the panel's Extrude row sets Distance, One side or Symmetric, and Taper (Another adds a second Extrude). The selected profile's sizes can be typed in the panel. Each shape drawn, drag and typed size is one undo step.
- **Bake** (Properties, on any sketch item): each Extrude's solid saved as `assets/models/<name>.sketch.glb` (with `_COL` collision pieces) and kept as a MeshPart in a Model named after the sketch where it was; the sketch goes, as one undo step (the files stay). Open the file in the Model Studio to keep shaping it.

## From scripts

`Sketch:AddRectangle(center, size, cornerRadius?)`, `AddCircle(center, radius)`, `AddPolygon(center, radius, sides)`, `AddSlot(center, length, width)`, `AddPath(corners)` (Linear points; set TangentMode to curve them) return the SketchProfile; `Extrude(distance)` returns the Extrude; `ToWorld(point, up?)` and `ToPlane(position)` turn points between the sketch and the world. Enums `Enum.SketchShape` and `Enum.ExtrudeDirection`.

## Not yet

Later stages (the plan in this project's thread): Cut and Hole (through the existing union code), Revolve, Sweep along a Spline and Loft, Fillet, Chamfer, Shell and Pattern, then parameters, constraints and a feature list. No dimension constraints, trimming or overlapping-shape merge yet.
