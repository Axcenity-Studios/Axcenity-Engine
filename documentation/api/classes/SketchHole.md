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

#### Pattern

```luau
SketchHole.Pattern: EnumSketchPattern | "None" | "Row" | "Grid" | "Circle"
```

None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).

#### PatternCount

```luau
SketchHole.PatternCount: number
```

How many copies, the original included (a Grid's count across the sketch's X).

#### PatternRows

```luau
SketchHole.PatternRows: number
```

A Grid's rows, along the sketch's Y.

#### PatternSpacing

```luau
SketchHole.PatternSpacing: Vector2
```

A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.

#### PatternCenter

```luau
SketchHole.PatternCenter: Vector2
```

The point on the sketch a Circle's copies turn round.

#### PatternAngle

```luau
SketchHole.PatternAngle: number
```

Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.

#### Formulas

```luau
SketchHole.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

#### Enabled

```luau
SketchHole.Enabled: boolean
```

Off, it's as if it weren't there: its hole goes until it's turned on again, and its settings are kept.

