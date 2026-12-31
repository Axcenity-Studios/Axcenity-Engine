---
description: "Inside a Terrain: places plants, props or models (Models) over the ground by itself, where its height, slope, layer and water settings allow, about Spacing units apart at Density, gathered into clumps by Clumping and keeping AvoidRadius from what the rules before it placed."
---

# ScatterRule

```luau
Instance.new("ScatterRule")
```

Inside a Terrain: places plants, props or models (Models) over the ground by itself, where its height, slope, layer and water settings allow, about Spacing units apart at Density, gathered into clumps by Clumping and keeping AvoidRadius from what the rules before it placed. Rules work in order, like TerrainLayers. What they place is made again on every device whenever the ground or the rules change (only the parts of the terrain that changed), and is never saved; Bake in the Terrain Studio keeps it as painted foliage.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
ScatterRule.Enabled: boolean
```

If false, the rule places nothing. True by default.

#### Models

```luau
ScatterRule.Models: string
```

What it places, separated by `;`: model files such as "assets/models/pine.glb", or the built-in plants and props as "plant:Tree", "plant:Bush", "plant:Flower", "plant:Grass" and "prop:Crate". Each spot picks one. In the editor, select the rule and click props or models in the Assets panel to add or take them out.

#### Seed

```luau
ScatterRule.Seed: number
```

Which random layout it makes: the same seed, terrain and settings give the same layout on every device. 1 by default.

#### Spacing

```luau
ScatterRule.Spacing: number
```

About how far apart two of its spots are, in units (at least 1): the terrain is cut into squares this wide, each with one spot that's used or not. 8 by default.

#### Density

```luau
ScatterRule.Density: number
```

How many it places per 100 square units where the ground suits it, at most one per Spacing square. 1 by default.

```lua
local flowers = world.Terrain.Flowers
flowers.Density = 0.8
flowers.Seed = 42
```

#### MinHeight

```luau
ScatterRule.MinHeight: number
```

Nothing lower than this, in units above the terrain's bottom. 0 by default.

#### MaxHeight

```luau
ScatterRule.MaxHeight: number
```

Nothing higher than this, in units above the terrain's bottom (a tree line). 10000 by default.

#### HeightFade

```luau
ScatterRule.HeightFade: number
```

Units over which it thins out at MinHeight and MaxHeight. 4 by default.

#### MinSlope

```luau
ScatterRule.MinSlope: number
```

Nothing on ground flatter than this, in degrees. 0 by default.

#### MaxSlope

```luau
ScatterRule.MaxSlope: number
```

Nothing on ground steeper than this, in degrees. 35 by default.

#### SlopeFade

```luau
ScatterRule.SlopeFade: number
```

Degrees over which it thins out at MinSlope and MaxSlope. 5 by default.

#### Layer

```luau
ScatterRule.Layer: string
```

The name of a TerrainLayer of the same terrain: it places only where that layer covers at least LayerThreshold of the ground. Empty (the default) for any ground; a name the terrain doesn't have places nothing.

#### LayerThreshold

```luau
ScatterRule.LayerThreshold: number
```

0 to 1: how much of Layer the ground must have. 0.5 by default.

#### Clumping

```luau
ScatterRule.Clumping: number
```

0 to 1: 0 spreads it evenly, 1 gathers it into clumps ClumpSize units across with gaps between. 0 by default.

#### ClumpSize

```luau
ScatterRule.ClumpSize: number
```

Units across its clumps. 48 by default.

#### Randomness

```luau
ScatterRule.Randomness: number
```

0 to 1: how far each spot strays from an even grid, as a share of Spacing. 0.8 by default keeps any two spots at least a fifth of Spacing apart; 1 leaves no rows to see where it fills most of its spots, as a forest does.

#### AvoidRadius

```luau
ScatterRule.AvoidRadius: number
```

Units it keeps from anything the ScatterRules before it (above it in the terrain) placed, such as bushes keeping clear of trees. 0 by default.

#### GatherRadius

```luau
ScatterRule.GatherRadius: number
```

Units round anything the ScatterRules before it (above it in the terrain) placed that it keeps within, so pebbles and twigs gather at the foot of grass tufts. 0 (the default) places anywhere.

#### AvoidRule

```luau
ScatterRule.AvoidRule: string
```

The name of one ScatterRule before it whose placings AvoidRadius keeps clear of, such as saplings keeping out from under the trees but not from the moss. Empty (the default) keeps clear of every rule before it.

#### GatherRule

```luau
ScatterRule.GatherRule: string
```

The name of one ScatterRule before it that GatherRadius keeps round, such as needles and cones under the trees of one rule. Empty (the default) gathers round every rule before it; a name no rule before it has gathers round nothing.

#### Underwater

```luau
ScatterRule.Underwater: boolean
```

If true, it may place under the terrain's water too. False by default.

#### Floats

```luau
ScatterRule.Floats: boolean
```

If true, it places only on water (the terrain's or painted water) and lies on its surface, like duckweed or lily pads. False by default.

#### ShoreWidth

```luau
ScatterRule.ShoreWidth: number
```

Units from the edge of water (the terrain's or painted) that it keeps within, on the bank or in the water, thinning out towards the far side, so reeds and sedges gather round ponds. 0 (the default) places anywhere.

#### PaintedWaterOnly

```luau
ScatterRule.PaintedWaterOnly: boolean
```

If true, only painted water (ponds, lakes and rivers) counts for it, not the terrain's own water: it keeps off a sea, and ShoreWidth follows the painted water's edge only, so a pond's reeds don't line a sea made later. False by default; the Lake brush's and River tool's bank plants have it.

#### RotationRange

```luau
ScatterRule.RotationRange: Vector2
```

Each is turned round its up by a random number of degrees between X and Y. (0, 360) by default.

#### ScaleRange

```luau
ScatterRule.ScaleRange: Vector2
```

Each is its own size times a random number between X and Y. (0.85, 1.15) by default.

#### CanCollide

```luau
ScatterRule.CanCollide: boolean
```

If true, parts and characters bump into what it places, as into painted foliage marked solid. False by default.

#### CastShadow

```luau
ScatterRule.CastShadow: boolean
```

If false, what it places casts no shadow, in the shadow maps or ray traced: for ground cover too small for its shadow to show (fine grass, weeds, leaf litter), which contact shadows still ground. Changing it makes its plants again. True by default.

#### AlignToSlope

```luau
ScatterRule.AlignToSlope: number
```

0 to 1: how far what it places leans with the ground's slope. 0 (the default) stands straight up, as trees grow; 1 stands square to the ground, as rocks and grass on a hillside do.

#### SinkDepth

```luau
ScatterRule.SinkDepth: number
```

Units what it places sinks into the ground (at scale 1; a bigger one sinks more), so a trunk or rock on a slope doesn't show its base. 0 by default.

#### AvoidParts

```luau
ScatterRule.AvoidParts: boolean
```

If true (the default), it places nothing under or into anchored, colliding parts standing on or near the ground (lower than 12 units above it), such as a house's walls and floor or a placed rock. Moving such a part remakes only the ground near it.

#### PartMargin

```luau
ScatterRule.PartMargin: number
```

Units past those parts' sides it keeps clear, with AvoidParts. 1 by default.

