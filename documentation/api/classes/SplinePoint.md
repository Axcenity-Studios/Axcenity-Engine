---
description: "One point of the Spline it's in: where the curve passes (Position), and how it bends there (TangentMode, InTangent and OutTangent)."
---

# SplinePoint

```luau
Instance.new("SplinePoint")
```

One point of the Spline it's in: where the curve passes (Position), and how it bends there (TangentMode, InTangent and OutTangent).

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
SplinePoint.Position: Vector3
```

Where the curve passes, in the world. Its place among the Spline's children is its place along the curve.

#### TangentMode

```luau
SplinePoint.TangentMode: EnumSplineTangentMode | "Auto" | "Linear" | "Free"
```

How the curve bends here: `Enum.SplineTangentMode.Auto` (the default) passes through smoothly, from where its neighbors are; `Linear` heads straight for its neighbors (two Linear points are joined by a straight line); `Free` uses InTangent and OutTangent.

#### InTangent

```luau
SplinePoint.InTangent: Vector3
```

With TangentMode Free: from the point to the handle the curve arrives along, in units.

#### OutTangent

```luau
SplinePoint.OutTangent: Vector3
```

With TangentMode Free: from the point to the handle the curve leaves along, in units. Longer handles bend the curve further their way.

#### Elevation

```luau
SplinePoint.Elevation: any
```

For a road (a TerrainPath) on the Spline, what holds it up from this point to the next: `Enum.RoadElevation.Ground` (the default) follows the ground with FollowGround; `Embankment`, `Bridge` and `Tunnel` are at the points' own heights, and a stretch from a Ground point eases up to them as a ramp; `Automatic` (what the Draw Road tool sets) is picked from the point's height over the ground or a block's top: on the ground within about 1 unit of it, a `Bridge` above it, a `Tunnel` below it. Apply fills an embankment up to the road with sloped sides, and leaves the ground alone under a bridge or over a tunnel. A road off the ground only joins roads at about its height.

#### Straight

```luau
SplinePoint.Straight: boolean
```

When true, the curve runs in a straight line from this point to the next, and the stretches either side leave that line along it, so a road's straight and its curves meet smoothly. False (the default) bends through the point as its TangentMode says.

#### Smoothing

```luau
SplinePoint.Smoothing: number
```

With TangentMode Auto: how far the curve rounds out on both sides of the point, its handles this many times as long as usual, from 0.25 to 3. 1 (the default) is the usual smooth curve. Dragging a road's point in the editor raises it where the bend would otherwise be too tight for the road.

