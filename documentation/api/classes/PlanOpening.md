---
description: "Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall."
---

# PlanOpening

```luau
Instance.new("PlanOpening")
```

Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall. A door gets a frame, a window a frame, a sill and glass. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanOpening.Wall: Instance?
```

The PlanWall it's cut into, in the same FloorPlan. With none, it cuts nothing.

#### Kind

```luau
PlanOpening.Kind: any
```

Door, Window (with a frame, sill and glass) or Opening (a plain hole).

#### Offset

```luau
PlanOpening.Offset: number
```

How far along its wall its middle is, in units from the wall's Start. Kept inside the wall.

#### Width

```luau
PlanOpening.Width: number
```

How wide its hole is, in units.

#### Height

```luau
PlanOpening.Height: number
```

How tall its hole is, in units, up to the top of its wall.

#### Sill

```luau
PlanOpening.Sill: number
```

How far above the floor its hole starts, in units. A door's is 0.

