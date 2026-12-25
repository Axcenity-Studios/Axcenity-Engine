---
description: "Inside a Sketch: a solid made by turning the sketch's outermost shapes Angle degrees round its X or Y axis (through its origin): a column, a baluster, a vase."
---

# Revolve

```luau
Instance.new("Revolve")
```

Inside a Sketch: a solid made by turning the sketch's outermost shapes Angle degrees round its X or Y axis (through its origin): a column, a baluster, a vase. A shape must keep to one side of the axis. It's a MeshPart named Body, made again on every device whenever the sketch changes and never saved. Add one with Sketch:Revolve.

It also has every member of [Instance](Instance.md).

### Properties

#### Axis

```luau
Revolve.Axis: EnumRevolveAxis | "X" | "Y"
```

X or Y: the sketch's axis, through its origin, that it turns round (`RevolveAxis`).

#### Angle

```luau
Revolve.Angle: number
```

Degrees it turns: 360 all the way round; less leaves flat ends (negative turns the other way).

#### Material

```luau
Revolve.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the solid is made of.

#### Color

```luau
Revolve.Color: Color
```

The solid's color.

#### MaterialVariant

```luau
Revolve.MaterialVariant: string
```

A custom material for the solid, by name, in place of Material's own look.

#### TileSize

```luau
Revolve.TileSize: number
```

How many units one repeat of its material's texture covers.

#### CanCollide

```luau
Revolve.CanCollide: boolean
```

Whether things bump into the solid.

#### CastShadow

```luau
Revolve.CastShadow: boolean
```

Whether the solid casts a shadow.

#### Shapes

```luau
Revolve.Shapes: string
```

The names of the sketch's shapes it turns, one a line; "" uses every shape.

#### Pattern

```luau
Revolve.Pattern: EnumSketchPattern | "None" | "Row" | "Grid" | "Circle"
```

None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).

#### PatternCount

```luau
Revolve.PatternCount: number
```

How many copies, the original included (a Grid's count across the sketch's X).

#### PatternRows

```luau
Revolve.PatternRows: number
```

A Grid's rows, along the sketch's Y.

#### PatternSpacing

```luau
Revolve.PatternSpacing: Vector2
```

A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.

#### PatternCenter

```luau
Revolve.PatternCenter: Vector2
```

The point on the sketch a Circle's copies turn round.

#### PatternAngle

```luau
Revolve.PatternAngle: number
```

Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.

#### Formulas

```luau
Revolve.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

#### Enabled

```luau
Revolve.Enabled: boolean
```

Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.

