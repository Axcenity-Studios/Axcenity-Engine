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

The solid's colour.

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

