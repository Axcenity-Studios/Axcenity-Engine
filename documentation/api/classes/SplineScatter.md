---
description: "Inside a Spline: places the models Models names along the curve every Spacing units, or inside a Closed spline at Density, each turned, scaled and moved at random from Seed and stood on the surface below (none where it's steeper than MaxSlope)."
---

# SplineScatter

```luau
Instance.new("SplineScatter")
```

Inside a Spline: places the models Models names along the curve every Spacing units, or inside a Closed spline at Density, each turned, scaled and moved at random from Seed and stood on the surface below (none where it's steeper than MaxSlope). What it places is made again whenever the spline or its settings change and when the game starts; it's its children, but never saved (Bake in the editor keeps it).

It also has every member of [Instance](Instance.md).

### Properties

#### Models

```luau
SplineScatter.Models: string
```

The model files it places, separated by `;`, such as "assets/models/tree.glb; assets/models/rock.glb". Each spot picks one. In the editor, click models in the Assets panel while it's selected to add or take them out.

#### Seed

```luau
SplineScatter.Seed: number
```

Which random layout it makes: the same seed, spline and settings give the same layout every time. 1 by default.

#### Spacing

```luau
SplineScatter.Spacing: number
```

Units between models along the curve (at least 0.5). 8 by default.

#### FillInside

```luau
SplineScatter.FillInside: boolean
```

If true, it fills the inside of a Closed spline at Density instead of placing models along the curve. False by default.

#### Density

```luau
SplineScatter.Density: number
```

Models per 100 square units inside a Closed spline, with FillInside. 1 by default.

#### RotationRange

```luau
SplineScatter.RotationRange: Vector2
```

Each model is turned round its up by a random number of degrees between X and Y. (0, 360) by default.

#### ScaleRange

```luau
SplineScatter.ScaleRange: Vector2
```

Each model is its own size times a random number between X and Y. (1, 1) by default.

#### Offset

```luau
SplineScatter.Offset: number
```

Each model along the curve is moved up to this many units to one side or the other at random. 0 by default.

#### AlignToSurface

```luau
SplineScatter.AlignToSurface: boolean
```

If true (the default), each model stands out from the surface below it, tilted with the ground; if false, upright.

#### MaxSlope

```luau
SplineScatter.MaxSlope: number
```

Ground steeper than this many degrees gets no model. 35 by default.

#### CanCollide

```luau
SplineScatter.CanCollide: boolean
```

If true (the default), the models it places collide.

#### RemovedSpots

```luau
SplineScatter.RemovedSpots: string
```

Where the models taken away by hand grew, across the ground (X,Z), separated by spaces, such as "12,3 7.5,-1": in the editor, select one of its models in the Scene View and press Delete. When the layout is made again, the spot nearest each place within half the spacing stays empty, so it stays where it was taken away when the line gets longer or its spacing changes. Empty by default.

#### MovedSpots

```luau
SplineScatter.MovedSpots: string
```

The models moved by hand, separated by `;`, each as where it grew and where it was put across the ground, its turn in degrees, its scale and its model file, such as "5,1>7,3 45 1 assets/models/tree.glb": in the editor, drag one of its models in the Scene View. When the layout is made again, the spot nearest where it grew within half the spacing is left out and it stands where it was put. Empty by default.

