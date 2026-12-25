---
description: "Inside a FloorPlan: stairs from Start (the middle of the bottom step) up to the floor above, in risers all the same height and none taller than StepHeight."
---

# PlanStair

```luau
Instance.new("PlanStair")
```

Inside a FloorPlan: stairs from Start (the middle of the bottom step) up to the floor above, in risers all the same height and none taller than StepHeight. Straight stairs run from Start to End; L and U stairs climb half way along Start to End to a landing and turn (a quarter or half turn, Turn Left or Right seen walking up) for their second flight; a Spiral winds once round a post at Start, its treads reaching out to End. A FloorPlan inside this one is the level above: its floors (and this plan's ceilings) leave a stairwell over the stairs. Its steps are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanStair.Start: Vector2
```

The middle of its bottom step, on the plan (X across, Y deep, in units); for a spiral, the middle of its post.

#### End

```luau
PlanStair.End: Vector2
```

Where its first flight ends, on the plan: the top of straight stairs, the landing of L and U stairs, and a point on a spiral's edge (its treads reach out this far).

#### Shape

```luau
PlanStair.Shape: any
```

Straight, L (a quarter turn at a landing half way up), U (a half turn, the second flight running back beside the first) or Spiral (`PlanStairShape`).

#### Turn

```luau
PlanStair.Turn: any
```

Which way L and U stairs turn, and a spiral winds, seen walking up them: Left or Right (`PlanStairTurn`).

#### Width

```luau
PlanStair.Width: number
```

How wide its flights and landing are, in units. A spiral's size comes from End.

#### Base

```luau
PlanStair.Base: number
```

How high on the plan its foot stands, in units: 0 (the default) is the floor. Stairs climbing to the floor above climb that much less. Straight stairs carrying on from another start at its top.

#### Rise

```luau
PlanStair.Rise: number
```

How high it climbs, in units; 0 (the default) climbs to the floor of the level above: its plan's WallHeight and FloorThickness. Straight stairs whose Start is another's End carry on from it with a landing between; the flights with Rise 0 share what's left of the climb by their length.

#### StepHeight

```luau
PlanStair.StepHeight: number
```

The tallest a step may be, in units; Rise is split into as few equal risers as that allows.

#### Railing

```luau
PlanStair.Railing: any
```

Which sides have a railing, seen walking up: None (the default), Left, Right or Both (`PlanStairRailing`). A handrail RailingHeight above the steps' front edges, two balusters a step, posts at the ends and round a landing's open edges; a spiral's is round its outside.

#### RailingHeight

```luau
PlanStair.RailingHeight: number
```

Units its handrail is above the steps' front edges and over a landing (3).

#### RailingStyle

```luau
PlanStair.RailingStyle: any
```

How its railings are built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.

#### Solid

```luau
PlanStair.Solid: boolean
```

Filled in down to the floor (the default); off, open stairs: each step a tread on a stringer each side, and landings slabs on posts. Spirals are always open.

#### Nosing

```luau
PlanStair.Nosing: number
```

How far each tread reaches out over the riser below it, in units (0.1; 0 to 0.5). Solid steps get a lip there; open treads are that much deeper.

#### OpenRisers

```luau
PlanStair.OpenRisers: boolean
```

Open stairs (Solid off) have nothing between their treads (the default); off, a riser board closes each step.

#### LandingDepth

```luau
PlanStair.LandingDepth: number
```

How deep the landing at its top is along the way up, in units, where another flight carries on from it. 0 (the default) is as deep as the wider flight is wide.

#### WellRailing

```luau
PlanStair.WellRailing: boolean
```

If true (the default), the level above gets a railing round its stairwell, but not where the stairs come up. Spirals have none.

#### WallHandrail

```luau
PlanStair.WallHandrail: boolean
```

If true (the default), each side of a flight with no railing but a wall beside it gets a handrail on the wall, on brackets, reaching on past the steps where they meet a floor, its ends returning into the wall.

#### SmoothCollision

```luau
PlanStair.SmoothCollision: boolean
```

If true (the default), characters walk up and down its flights on an unseen ramp, one smooth slope instead of a bump at each step. A flight steeper than 44 degrees is climbed step by step.

#### Material

```luau
PlanStair.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What its steps are made of.

#### MaterialVariant

```luau
PlanStair.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanStair.Color: Color
```

The color of its steps.

#### Style

```luau
PlanStair.Style: any
```

How its treads, risers and sides are built (`PlanStairStyle`): Basic (the default, the plain look of stairs from before styles), Residential (hardwood treads, painted risers and skirt boards on cut stringers), Industrial (grating treads between steel channel stringers), Concrete (cast steps with a nosing lip), Stone (stone treads and risers on a concrete core clad in the same stone), Modern (thick treads on brackets off one steel spine) or Deck (boards on sawtooth stringers). Setting it from the Floor Plan panel also sets its materials, colors, Nosing and railing look; setting it from a script changes only how it's built.

#### Underside

```luau
PlanStair.Underside: any
```

What's under its flights and landings (`PlanUnderside`): Solid (the default) fills them in down to the floor, Supports stands them on posts and beams that suit its Style, Open leaves nothing under them (a finished underside), and Custom leaves room for your own PlanColumns and PlanBeams: a column under it with no Height of its own reaches up to its underside. Stairs from before undersides with Solid off are Supports.

#### RiserColor

```luau
PlanStair.RiserColor: Color
```

Its risers' color (the riser boards, or a stone stair's riser faces), for styles that have them.

#### RiserMaterialVariant

```luau
PlanStair.RiserMaterialVariant: string
```

A material file its risers are drawn with, tinted by RiserColor. Empty for paint.

#### SideColor

```luau
PlanStair.SideColor: Color
```

Its sides' color: the stringers, skirt boards, spine or core, and the supports under it.

#### SideMaterialVariant

```luau
PlanStair.SideMaterialVariant: string
```

A material file its sides are drawn with, tinted by SideColor. Empty for paint.

