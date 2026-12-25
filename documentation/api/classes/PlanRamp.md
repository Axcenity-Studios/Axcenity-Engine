---
description: "Inside a FloorPlan: a ramp from Start (the middle of its foot) up to End, Width wide, climbing Rise from Base but never steeper than 1 up in Slope along (12 by default), with a flat rest landing LandingLength long after every MostRise of climb."
---

# PlanRamp

```luau
Instance.new("PlanRamp")
```

Inside a FloorPlan: a ramp from Start (the middle of its foot) up to End, Width wide, climbing Rise from Base but never steeper than 1 up in Slope along (12 by default), with a flat rest landing LandingLength long after every MostRise of climb. A line too short for Rise at that slope climbs only what fits. Solid down to the floor, railed on the sides Railing asks. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanRamp.Start: Vector2
```

The middle of its foot, on the plan (X across, Y deep, in units).

#### End

```luau
PlanRamp.End: Vector2
```

The middle of its top, on the plan.

#### Width

```luau
PlanRamp.Width: number
```

How wide it is, in units (4).

#### Base

```luau
PlanRamp.Base: number
```

How high on the plan its foot stands, in units: 0 is the floor.

#### Rise

```luau
PlanRamp.Rise: number
```

How high it climbs, in units (2). If its line is too short to climb that at its Slope with the landings it needs, it climbs only what fits.

#### Slope

```luau
PlanRamp.Slope: number
```

The steepest it may be: 1 unit up for this many along (12, the usual limit for a wheelchair ramp).

#### MostRise

```luau
PlanRamp.MostRise: number
```

The most it climbs before a flat rest landing, in units (2.2).

#### LandingLength

```luau
PlanRamp.LandingLength: number
```

How long each rest landing is, in units (4.4).

#### Railing

```luau
PlanRamp.Railing: any
```

Which sides have a railing, seen going up: None, Left, Right or Both (the default).

#### RailingHeight

```luau
PlanRamp.RailingHeight: number
```

How high its handrail is above the ramp, in units (2.6).

#### RailingStyle

```luau
PlanRamp.RailingStyle: any
```

How its railings are built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.

#### Material

```luau
PlanRamp.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of.

#### MaterialVariant

```luau
PlanRamp.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanRamp.Color: Color
```

Its color.

#### Underside

```luau
PlanRamp.Underside: any
```

What's under it (`PlanUnderside`): Solid (the default) fills it in down to the ground, Supports stands it on concrete posts and beams, Open leaves nothing under it, and Custom leaves room for your own PlanColumns and PlanBeams.

