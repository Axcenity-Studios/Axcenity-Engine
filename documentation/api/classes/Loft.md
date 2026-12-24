---
description: "Inside a Sketch: a solid from the sketch's biggest shape to the biggest shape of the Sketch in To, such as a square base rising into a round top."
---

# Loft

```luau
Instance.new("Loft")
```

Inside a Sketch: a solid from the sketch's biggest shape to the biggest shape of the Sketch in To, such as a square base rising into a round top. Each shape is resampled to the same number of points and lined up with the other. It's a MeshPart named Body, made again on every device whenever either sketch changes and never saved. Add one with Sketch:Loft.

It also has every member of [Instance](Instance.md).

### Properties

#### To

```luau
Loft.To: Instance?
```

The Sketch whose biggest shape the solid goes to, from its own sketch's biggest shape.

#### Material

```luau
Loft.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the solid is made of.

#### Color

```luau
Loft.Color: Color
```

The solid's color.

#### MaterialVariant

```luau
Loft.MaterialVariant: string
```

A custom material for the solid, by name, in place of Material's own look.

#### TileSize

```luau
Loft.TileSize: number
```

How many units one repeat of its material's texture covers.

#### CanCollide

```luau
Loft.CanCollide: boolean
```

Whether things bump into the solid.

#### CastShadow

```luau
Loft.CastShadow: boolean
```

Whether the solid casts a shadow.

#### Pattern

```luau
Loft.Pattern: EnumSketchPattern | "None" | "Row" | "Grid" | "Circle"
```

None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).

#### PatternCount

```luau
Loft.PatternCount: number
```

How many copies, the original included (a Grid's count across the sketch's X).

#### PatternRows

```luau
Loft.PatternRows: number
```

A Grid's rows, along the sketch's Y.

#### PatternSpacing

```luau
Loft.PatternSpacing: Vector2
```

A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.

#### PatternCenter

```luau
Loft.PatternCenter: Vector2
```

The point on the sketch a Circle's copies turn round.

#### PatternAngle

```luau
Loft.PatternAngle: number
```

Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.

#### Formulas

```luau
Loft.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

#### Enabled

```luau
Loft.Enabled: boolean
```

Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.

