---
description: "Inside a FloorPlan: a downspout placed by hand under the gutter nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Downspout tool places them)."
---

# PlanDownspout

```luau
Instance.new("PlanDownspout")
```

Inside a FloorPlan: a downspout placed by hand under the gutter nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Downspout tool places them). It makes nothing itself: the roof runs the pipe down the wall to the ground.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanDownspout.Point: Vector2
```

Where it is on the plan (X across, Y deep, in units): the downspout comes down from the gutter nearest it, within 6, at the point on that gutter nearest it (at least a little in from an open gutter's ends).

