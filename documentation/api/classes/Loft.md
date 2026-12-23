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

The solid's colour.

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

