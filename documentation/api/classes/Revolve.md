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

The solid's colour.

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

