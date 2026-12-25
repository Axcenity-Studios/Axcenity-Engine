---
description: "Inside a Sketch: a solid made by carrying the sketch's shapes along the Spline in Path, as a handrail, moulding, gutter or trim, its corners mitred or rounded."
---

# Sweep

```luau
Instance.new("Sweep")
```

Inside a Sketch: a solid made by carrying the sketch's shapes along the Spline in Path, as a handrail, moulding, gutter or trim, its corners mitred or rounded. The shapes are drawn across the path: the sketch's X is the path's right and its Y is up, with the origin on the path, wherever the sketch itself stands. Every outermost shape is swept (shapes inside others are left out). It's a MeshPart named Body, made again on every device whenever the sketch or the spline changes and never saved. Add one with Sketch:Sweep; Sketch:AddMoulding draws a built-in profile to sweep.

It also has every member of [Instance](Instance.md).

### Properties

#### Path

```luau
Sweep.Path: Instance?
```

The Spline it follows. A Closed spline makes a ring with no ends.

#### Joins

```luau
Sweep.Joins: EnumSweepJoins | "Mitre" | "Round"
```

Mitre (sharp corners) or Round (corners bent round JoinRadius) (`SweepJoins`).

#### JoinRadius

```luau
Sweep.JoinRadius: number
```

With Joins Round: how far round each corner bends, in units (less where the stretches are too short).

#### Flip

```luau
Sweep.Flip: boolean
```

Puts the shapes on the path's left instead of its right.

#### Material

```luau
Sweep.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the solid is made of.

#### Color

```luau
Sweep.Color: Color
```

The solid's color.

#### MaterialVariant

```luau
Sweep.MaterialVariant: string
```

A custom material for the solid, by name, in place of Material's own look.

#### TileSize

```luau
Sweep.TileSize: number
```

How many units one repeat of its material's texture covers.

#### CanCollide

```luau
Sweep.CanCollide: boolean
```

Whether things bump into the solid.

#### CastShadow

```luau
Sweep.CastShadow: boolean
```

Whether the solid casts a shadow.

#### Shapes

```luau
Sweep.Shapes: string
```

The names of the sketch's shapes it carries along its Path, one a line; "" uses every shape.

#### Pattern

```luau
Sweep.Pattern: EnumSketchPattern | "None" | "Row" | "Grid" | "Circle"
```

None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).

#### PatternCount

```luau
Sweep.PatternCount: number
```

How many copies, the original included (a Grid's count across the sketch's X).

#### PatternRows

```luau
Sweep.PatternRows: number
```

A Grid's rows, along the sketch's Y.

#### PatternSpacing

```luau
Sweep.PatternSpacing: Vector2
```

A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.

#### PatternCenter

```luau
Sweep.PatternCenter: Vector2
```

The point on the sketch a Circle's copies turn round.

#### PatternAngle

```luau
Sweep.PatternAngle: number
```

Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.

#### Formulas

```luau
Sweep.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

#### Enabled

```luau
Sweep.Enabled: boolean
```

Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.

