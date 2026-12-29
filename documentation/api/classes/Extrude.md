---
description: "Inside a Sketch: a solid made by pushing every closed shape of the sketch Distance off its plane (both ways when Symmetric), its sides leaning in by Taper, with holes right through it."
---

# Extrude

```luau
Instance.new("Extrude")
```

Inside a Sketch: a solid made by pushing every closed shape of the sketch Distance off its plane (both ways when Symmetric), its sides leaning in by Taper, with holes right through it. It's a MeshPart named Body, made again on every device whenever the sketch changes and never saved; it collides with its holes left open. With Operation Cut it makes no solid: its shapes are cut out of every sketch solid they reach instead.

It also has every member of [Instance](Instance.md).

### Properties

#### Distance

```luau
Extrude.Distance: number
```

How far the solid rises off the sketch, in units; below it when negative.

#### Direction

```luau
Extrude.Direction: EnumExtrudeDirection | "OneSide" | "Symmetric"
```

OneSide (from StartOffset up Distance) or Symmetric (half Distance to each side of the sketch) (`ExtrudeDirection`).

#### StartOffset

```luau
Extrude.StartOffset: number
```

How far off the sketch a OneSide solid starts.

#### Taper

```luau
Extrude.Taper: number
```

Degrees its sides lean in as it rises (out when negative), like a draft angle.

#### Material

```luau
Extrude.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the solid is made of.

#### Color

```luau
Extrude.Color: Color
```

The solid's color.

#### MaterialVariant

```luau
Extrude.MaterialVariant: string
```

A custom material for the solid, by name, in place of Material's own look.

#### TileSize

```luau
Extrude.TileSize: number
```

How many units one repeat of its material's texture covers.

#### CanCollide

```luau
Extrude.CanCollide: boolean
```

Whether things bump into the solid (through its holes too).

#### CastShadow

```luau
Extrude.CastShadow: boolean
```

Whether the solid casts a shadow.

#### Operation

```luau
Extrude.Operation: EnumExtrudeOperation | "NewBody" | "Cut"
```

NewBody makes a solid of the shapes; Cut cuts them out of every sketch solid they reach (and of parts, with the editor's Cut Parts) (`ExtrudeOperation`).

#### Edges

```luau
Extrude.Edges: EnumExtrudeEdges | "Sharp" | "Fillet" | "Chamfer"
```

Sharp, Fillet (rounded) or Chamfer (cut off flat): how the edges round its caps are finished (`ExtrudeEdges`). An open end of a hollow one stays sharp.

#### EdgeSize

```luau
Extrude.EdgeSize: number
```

How far in a Fillet or Chamfer reaches, in units.

#### EdgesOn

```luau
Extrude.EdgesOn: EnumExtrudeEdgeEnds | "Both" | "Top" | "Bottom"
```

Both, Top or Bottom: which caps' edges Edges finishes (`ExtrudeEdgeEnds`).

#### ShellThickness

```luau
Extrude.ShellThickness: number
```

Hollows the solid out to walls this thick, in units (a shell); 0 leaves it solid.

#### ShellOpen

```luau
Extrude.ShellOpen: EnumShellOpen | "Top" | "Bottom" | "Both"
```

Top, Bottom or Both: which ends of a hollow solid are open (`ShellOpen`).

#### Shapes

```luau
Extrude.Shapes: string
```

The names of the sketch's shapes it's made from, one a line (a shape inside one goes with it as a hole); "" uses every shape.

#### Pattern

```luau
Extrude.Pattern: EnumSketchPattern | "None" | "Row" | "Grid" | "Circle"
```

None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).

#### PatternCount

```luau
Extrude.PatternCount: number
```

How many copies, the original included (a Grid's count across the sketch's X).

#### PatternRows

```luau
Extrude.PatternRows: number
```

A Grid's rows, along the sketch's Y.

#### PatternSpacing

```luau
Extrude.PatternSpacing: Vector2
```

A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.

#### PatternCenter

```luau
Extrude.PatternCenter: Vector2
```

The point on the sketch a Circle's copies turn round.

#### PatternAngle

```luau
Extrude.PatternAngle: number
```

Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.

#### Formulas

```luau
Extrude.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

#### Enabled

```luau
Extrude.Enabled: boolean
```

Off, it's as if it weren't there: its solid, or what it cuts goes until it's turned on again, and its settings are kept.

