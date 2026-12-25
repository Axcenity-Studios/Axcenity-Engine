---
description: "Inside a FloorPlan: a column standing at Point on the plan, from Base (0: the floor) up to Height (0: as high as the plan's walls), Width across, Round or Square, with a wider base and a cap unless Trim is off."
---

# PlanColumn

```luau
Instance.new("PlanColumn")
```

Inside a FloorPlan: a column standing at Point on the plan, from Base (0: the floor) up to Height (0: as high as the plan's walls), Width across, Round or Square, with a wider base and a cap unless Trim is off. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanColumn.Point: Vector2
```

The middle of its foot, on the plan (X across, Y deep, in units).

#### Base

```luau
PlanColumn.Base: number
```

How high on the plan its foot stands: 0 (the default) is the floor.

#### Height

```luau
PlanColumn.Height: number
```

How tall it is. 0 (the default) reaches up to the lowest beam, stairs or ramp over it, else as high as the plan's walls.

#### Width

```luau
PlanColumn.Width: number
```

How wide its shaft is across, in units (1 by default); its base and cap are a third wider.

#### Shape

```luau
PlanColumn.Shape: any
```

Its shaft across: Round (the default, turned, narrowing a little towards its top) or Square.

#### Trim

```luau
PlanColumn.Trim: boolean
```

If true (the default), it has a wider base at its foot and a cap at its top, when it's tall enough for them.

#### Material

```luau
PlanColumn.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of.

#### MaterialVariant

```luau
PlanColumn.MaterialVariant: string
```

A material file it's drawn with instead of Material. Empty for none.

#### Color

```luau
PlanColumn.Color: Color
```

Its color.

