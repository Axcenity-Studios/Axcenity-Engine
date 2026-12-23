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

