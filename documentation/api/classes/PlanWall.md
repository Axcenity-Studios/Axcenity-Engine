---
description: "Inside a FloorPlan: a straight wall from Start to End on the plan, Height tall and Thickness thick (0 takes the plan's)."
---

# PlanWall

```luau
Instance.new("PlanWall")
```

Inside a FloorPlan: a straight wall from Start to End on the plan, Height tall and Thickness thick (0 takes the plan's). Its ends join the walls that meet them with a mitre, and its PlanOpenings cut holes in it. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanWall.Start: Vector2
```

One end of the wall on its FloorPlan, in units: X across, Y deep. Walls whose ends are at the same place share a corner.

#### End

```luau
PlanWall.End: Vector2
```

The other end of the wall on its FloorPlan, in units.

#### Height

```luau
PlanWall.Height: number
```

How tall it is, in units. 0 (the default) takes its FloorPlan's WallHeight.

#### Thickness

```luau
PlanWall.Thickness: number
```

How thick it is, in units. 0 (the default) takes its FloorPlan's WallThickness.

#### Rise

```luau
PlanWall.Rise: number
```

How much higher its top is at End than at Start, in units: a sloping top, negative to slope down. Openings stay under it. 0 (the default) is level. The editor's up arrow on a corner sets it for every wall there.

#### OutsideFinish

```luau
PlanWall.OutsideFinish: any
```

Its own outside finish (`PlanWallFinish`), over the plan's OutsideFinish; Default (the default) takes the plan's, Plain leaves this wall bare. Only a wall on the outside of the building has an outside face.

#### OutsideFinishColor

```luau
PlanWall.OutsideFinishColor: Color
```

The colour its own outside finish is tinted; white shows it as pictured.

#### InsideFinish

```luau
PlanWall.InsideFinish: any
```

Its own inside finish (`PlanWallFinish`) on every face it has round a space, over its rooms' WallFinish and the plan's InsideFinish; Default (the default) takes theirs, Plain leaves it bare.

#### InsideFinishColor

```luau
PlanWall.InsideFinishColor: Color
```

The colour its own inside finish is tinted; white shows it as pictured.

