---
description: "Inside a FloorPlan: a railing from Start to End on the plan, for a balcony, a porch or round a stairwell: a post at each end (railings that meet share one), balusters at most Spacing apart and a level handrail Height above Base (0: the floor)."
---

# PlanRailing

```luau
Instance.new("PlanRailing")
```

Inside a FloorPlan: a railing from Start to End on the plan, for a balcony, a porch or round a stairwell: a post at each end (railings that meet share one), balusters at most Spacing apart and a level handrail Height above Base (0: the floor). Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanRailing.Start: Vector2
```

One end, on the plan.

#### End

```luau
PlanRailing.End: Vector2
```

The other end, on the plan.

#### Base

```luau
PlanRailing.Base: number
```

How high on the plan it stands, in units: 0 is the floor.

#### Rise

```luau
PlanRailing.Rise: number
```

How much higher its End stands than its Start, in units: a sloping railing, its balusters upright. 0 (the default) is level.

#### Height

```luau
PlanRailing.Height: number
```

Units its handrail is above what it stands on (3).

#### Spacing

```luau
PlanRailing.Spacing: number
```

The most units between balusters' middles (0.39: with 38 mm balusters, gaps under 100 mm). They stand evenly between the posts; styles other than Porch keep every gap under 100 mm whatever this is.

#### Style

```luau
PlanRailing.Style: any
```

How it's built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.

#### Material

```luau
PlanRailing.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of.

#### MaterialVariant

```luau
PlanRailing.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanRailing.Color: Color
```

The color of its posts, balusters and handrail.

