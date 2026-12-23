---
description: "Inside a Sketch: a round hole drilled at Position, Diameter wide and Depth down into the sketch solids under its plane, plain or with a Counterbore or Countersink head."
---

# SketchHole

```luau
Instance.new("SketchHole")
```

Inside a Sketch: a round hole drilled at Position, Diameter wide and Depth down into the sketch solids under its plane, plain or with a Counterbore or Countersink head. Add one with Sketch:AddHole or the editor's Hole tool.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
SketchHole.Position: Vector2
```

Where the hole is on its sketch's plane.

#### Diameter

```luau
SketchHole.Diameter: number
```

How wide the hole is.

#### Depth

```luau
SketchHole.Depth: number
```

How far down it goes from the sketch, into the solids under its plane.

#### HoleType

```luau
SketchHole.HoleType: EnumSketchHoleType | "Simple" | "Counterbore" | "Countersink"
```

Simple, Counterbore (a wider, flat-bottomed head) or Countersink (a cone-shaped head) (`SketchHoleType`).

#### HeadDiameter

```luau
SketchHole.HeadDiameter: number
```

How wide a Counterbore's or Countersink's head is at the face.

#### HeadDepth

```luau
SketchHole.HeadDepth: number
```

How deep a Counterbore's head goes.

#### CountersinkAngle

```luau
SketchHole.CountersinkAngle: number
```

A Countersink's cone, in degrees across (90 is common for screws).

