---
description: "Inside a FloorPlan: a beam from Start to End on the plan, its top at Top (0: the walls' tops), Depth tall and Width wide, for a porch's header, a span across an open room or ceiling beams."
---

# PlanBeam

```luau
Instance.new("PlanBeam")
```

Inside a FloorPlan: a beam from Start to End on the plan, its top at Top (0: the walls' tops), Depth tall and Width wide, for a porch's header, a span across an open room or ceiling beams. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanBeam.Start: Vector2
```

One end, on the plan (X across, Y deep, in units).

#### End

```luau
PlanBeam.End: Vector2
```

Its other end, on the plan.

#### Top

```luau
PlanBeam.Top: number
```

How high its top is on the plan. 0 (the default) is the walls' tops.

#### Depth

```luau
PlanBeam.Depth: number
```

How tall it is, top to bottom, in units (1 by default).

#### Width

```luau
PlanBeam.Width: number
```

How wide it is across, in units (0.6 by default).

#### Material

```luau
PlanBeam.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of.

#### MaterialVariant

```luau
PlanBeam.MaterialVariant: string
```

A material file it's drawn with instead of Material. Empty for none.

#### Color

```luau
PlanBeam.Color: Color
```

Its colour.

