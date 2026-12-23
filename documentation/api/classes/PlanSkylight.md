---
description: "Inside a FloorPlan: a skylight in the slope of its gable or hip PlanRoof over Point, Width along the slope's eave and Length up the slope, lined up with that eave."
---

# PlanSkylight

```luau
Instance.new("PlanSkylight")
```

Inside a FloorPlan: a skylight in the slope of its gable or hip PlanRoof over Point, Width along the slope's eave and Length up the slope, lined up with that eave. The roof leaves a hole for it, and it has a curb round the hole and glass over it, in the slope's plane. Over no slope (a flat or shed roof, a gable end, past the eaves) it makes nothing. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanSkylight.Point: Vector2
```

Its middle, seen from above, on the plan (X across, Y deep, in units): the slope of the plan's gable or hip roof over it is the one it sits in.

#### Width

```luau
PlanSkylight.Width: number
```

How wide it is along its slope's eave, in units (3 by default).

#### Length

```luau
PlanSkylight.Length: number
```

How long it is up its slope, along the slope itself, in units (4 by default).

#### Glass

```luau
PlanSkylight.Glass: any
```

Its glass: Clear (the default), Tinted or Frosted.

#### Color

```luau
PlanSkylight.Color: Color
```

Its curb's colour.

