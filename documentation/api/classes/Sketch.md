---
description: "A sketch (sketch modeling): a flat plane at Position, turned by Orientation, with 2D shapes drawn on it (SketchProfiles) and Extrudes that push them into solids."
---

# Sketch

```luau
Instance.new("Sketch")
```

A sketch (sketch modeling): a flat plane at Position, turned by Orientation, with 2D shapes drawn on it (SketchProfiles) and Extrudes that push them into solids. A shape inside another is a hole through it, and a shape inside that hole is an island again. Draw with AddRectangle, AddCircle, AddPolygon, AddSlot and AddPath, and make solids with Extrude; ToWorld and ToPlane turn points between the sketch and the world. In the editor, New Sketch (the Shape tab) places one on a part's face or the ground, its Sketch panel draws lines and Bezier curves, rectangles, circles, polygons and slots, and Bake keeps the solids as model files.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Sketch.Position: Vector3
```

Where its plane's origin is, in world units.

#### Orientation

```luau
Sketch.Orientation: Vector3
```

How its plane is turned, in degrees round X, Y and Z: at (0, 0, 0) it lies flat, its X along the world's X and its Y along the world's Z (as a FloorPlan's), and Extrudes rise up the world's Y.

#### Formulas

```luau
Sketch.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

### Functions

#### AddRectangle

```luau
Sketch:AddRectangle(center: Vector2, size: Vector2, cornerRadius: number?): SketchProfile
```

Draws a rectangle `size` across (width, depth) round `center` on the sketch, its corners rounded by `cornerRadius` (0 if left out), and returns its SketchProfile. A shape inside another is a hole.

#### AddCircle

```luau
Sketch:AddCircle(center: Vector2, radius: number): SketchProfile
```

Draws a circle of `radius` round `center` on the sketch and returns its SketchProfile.

#### AddPolygon

```luau
Sketch:AddPolygon(center: Vector2, radius: number, sides: number): SketchProfile
```

Draws a regular polygon of `sides` (3 to 64), its corners `radius` from `center`, and returns its SketchProfile.

#### AddSlot

```luau
Sketch:AddSlot(center: Vector2, length: number, width: number): SketchProfile
```

Draws a slot (a rectangle with round ends) `length` end to end and `width` across, along the sketch's X through `center` (set the profile's Rotation to turn it), and returns its SketchProfile.

#### AddPath

```luau
Sketch:AddPath(corners: {Vector2}): SketchProfile
```

Draws a closed path through `corners` (at least three), straight from one to the next and back to the first, and returns its SketchProfile with a SketchPoint for each corner. Set a point's TangentMode to Auto or Free to curve it.

#### Extrude

```luau
Sketch:Extrude(distance: number): Extrude
```

Adds an Extrude that pushes every closed shape of the sketch `distance` units off its plane (below it when negative), and returns it. Set its Direction, Taper, Material and Color as for any Extrude.

```lua
local sketch = Instance.new("Sketch")
sketch.Position = Vector3.new(0, 1, 0)
sketch.Parent = world
sketch:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6), 1)
sketch:AddCircle(Vector2.new(0, 0), 1.5) -- a hole through the plate
local plate = sketch:Extrude(0.5)
plate.Material = Enum.Material.Metal
```

#### AddHole

```luau
Sketch:AddHole(position: Vector2, diameter: number, depth: number): SketchHole
```

Adds a SketchHole at `position` on the sketch, `diameter` wide, drilled `depth` units down into the sketch solids under its plane, and returns it. Set its HoleType to Counterbore or Countersink for a wider head.

```lua
local sketch = Instance.new("Sketch")
sketch.Position = Vector3.new(0, 1, 0)
sketch.Parent = world
sketch:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6))
local plate = sketch:Extrude(-0.5) -- down from the sketch
for _, x in { -3, 3 } do
	local hole = sketch:AddHole(Vector2.new(x, 0), 0.4, 1)
	hole.HoleType = Enum.SketchHoleType.Countersink
	hole.HeadDiameter = 0.8
end
-- A Cut pushes all of its sketch's shapes, so a pocket gets a sketch of its own.
local pocket = Instance.new("Sketch")
pocket.Position = Vector3.new(0, 1, 0)
pocket.Parent = world
pocket:AddSlot(Vector2.new(0, 2), 3, 0.6)
local cut = pocket:Extrude(-0.25)
cut.Operation = Enum.ExtrudeOperation.Cut
```

#### AddMoulding

```luau
Sketch:AddMoulding(name: string, offset: Vector2?): SketchProfile
```

Draws one of the built-in moulding profiles as a Path SketchProfile, its points editable, `offset` from the sketch's origin (none if left out), and returns it: HandrailRound, HandrailOgee, Baseboard, Crown, Cornice, Fascia, Gutter, StringCourse or Plinth. Each is drawn as a Sweep carries it: X out from the wall or post it runs along, Y up from the path.

#### Sweep

```luau
Sketch:Sweep(path: Spline): Sweep
```

Adds a Sweep that carries every outermost shape of the sketch along `path` (a Spline), and returns it. The sketch's X is the path's right and its Y is up. Set its Joins, Flip, Material and Color as for any Sweep.

```lua
-- A handrail along a Spline whose points run up a stair and round a landing.
local rail = Instance.new("Sketch")
rail.Parent = world
rail:AddMoulding("HandrailOgee")
local sweep = rail:Sweep(world.StairRail)
sweep.Joins = Enum.SweepJoins.Round
sweep.JoinRadius = 0.5
sweep.Material = Enum.Material.Wood
```

#### Revolve

```luau
Sketch:Revolve(axis: string?, angle: number?): Revolve
```

Adds a Revolve that turns the sketch's shapes `angle` degrees (360 if left out) round its `axis`, "X" or "Y" ("Y" if left out), through its origin, and returns it.

```lua
-- A column: a strip beside the sketch's Y axis, turned all the way round.
local column = Instance.new("Sketch")
column.Orientation = Vector3.new(-90, 0, 0) -- stand the plane up, its Y axis vertical
column.Parent = world
column:AddRectangle(Vector2.new(0.4, 5), Vector2.new(0.8, 10))
local turned = column:Revolve("Y")
turned.Material = Enum.Material.Marble
```

#### Loft

```luau
Sketch:Loft(to: Sketch): Loft
```

Adds a Loft that makes a solid from this sketch's biggest shape to `to`'s (another Sketch), and returns it.

```lua
local base = Instance.new("Sketch")
base.Parent = world
base:AddRectangle(Vector2.new(0, 0), Vector2.new(4, 4))
local top = Instance.new("Sketch")
top.Position = Vector3.new(0, 6, 0)
top.Parent = world
top:AddCircle(Vector2.new(0, 0), 1)
base:Loft(top)
```

#### ToWorld

```luau
Sketch:ToWorld(point: Vector2, up: number?): Vector3
```

Where `point` on the sketch is in the world, `up` units off its plane (0 if left out).

#### ToPlane

```luau
Sketch:ToPlane(position: Vector3): Vector2
```

Where `position` in the world is on the sketch, however far off its plane.

