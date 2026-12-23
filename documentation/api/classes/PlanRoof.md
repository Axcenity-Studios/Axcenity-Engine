---
description: "Inside a FloorPlan: a roof over the outside of its walls, whatever their shape, standing on their tops."
---

# PlanRoof

```luau
Instance.new("PlanRoof")
```

Inside a FloorPlan: a roof over the outside of its walls, whatever their shape, standing on their tops. Its slopes rise Pitch degrees from the walls' outer faces and run on past them by Overhang: Hip slopes in from every wall to hips and ridges (the outline's straight skeleton), Gable leaves the short ends standing and walls them up to the ridge, Shed is one slope from the longest wall with the other walls filled up under it, and Flat is one slab. Put it in the top level. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Shape

```luau
PlanRoof.Shape: any
```

Flat (one slab), Shed (one slope rising from the longest wall), Gable (slopes meeting at a ridge, the short ends walled up to it) or Hip (every wall sloping in), over any outline (`PlanRoofShape`).

#### Pitch

```luau
PlanRoof.Pitch: number
```

How steeply its slopes rise, in degrees (0 to 75).

#### Overhang

```luau
PlanRoof.Overhang: number
```

How far its eaves reach out past the walls, in units.

#### Thickness

```luau
PlanRoof.Thickness: number
```

How thick its slopes are, in units.

#### Base

```luau
PlanRoof.Base: number
```

The height it stands on above the plan's ground, in units. 0 is the top of the lowest wall round what it covers, so a wing with lower walls gets a lower roof.

#### Fascia

```luau
PlanRoof.Fascia: boolean
```

If true (the default), a fascia board runs along its eaves over the slopes' cut edge, mitred round the corners (round a flat roof's edge too), in the plan's TrimColor. Eaves need an Overhang.

#### Gutters

```luau
PlanRoof.Gutters: boolean
```

If true (the default), a half-round gutter hangs on the fascia along a gable or hip roof's eaves, with a downspout down the wall to the ground at each end of a run (by each outside corner of a hip roof).

#### Material

```luau
PlanRoof.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's covered with; walled-up gable ends are the walls' material.

#### MaterialVariant

```luau
PlanRoof.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanRoof.Color: Color
```

Its colour.

