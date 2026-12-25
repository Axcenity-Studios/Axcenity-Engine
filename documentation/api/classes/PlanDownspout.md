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

#### Head

```luau
PlanDownspout.Head: any
```

What it has at the top of its run down the wall (`PlanDownspoutHead`): AsRoof (the default) takes its roof's DownspoutHead and DownspoutHeadModel; None leaves it without a head, Plain gives it the built-in one. HeadModel, when set, wins over both.

#### HeadModel

```luau
PlanDownspout.HeadModel: string
```

A head model of its own (a project or asset library file), over Head and its roof's head; "" (the default) for none. Set up as a wall piece: Y up, its front (-Z) facing out of the wall and its back face against it, drawn at its own size.

