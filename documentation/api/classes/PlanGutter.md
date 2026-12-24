---
description: "Inside a FloorPlan: a gutter placed by hand on the stretch of eaves nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Gutter tool places them)."
---

# PlanGutter

```luau
Instance.new("PlanGutter")
```

Inside a FloorPlan: a gutter placed by hand on the stretch of eaves nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Gutter tool places them). It makes nothing itself: the roof hangs the gutter, with its downspouts from PlanDownspouts.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanGutter.Point: Vector2
```

Where it is on the plan (X across, Y deep, in units): the stretch of eaves nearest it, within 6, gets a gutter. Gutters on stretches side by side are one gutter.

