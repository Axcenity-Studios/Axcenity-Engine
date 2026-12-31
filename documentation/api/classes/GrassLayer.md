---
description: "Inside a Terrain: wild grass drawn over the ground on the graphics card, with weeds, flowers, seed heads and dead brush among it."
---

# GrassLayer

```luau
Instance.new("GrassLayer")
```

Inside a Terrain: wild grass drawn over the ground on the graphics card, with weeds, flowers, seed heads and dead brush among it. Each tuft stands where the ground's Layer, slope and water let it grow, gathered into patches by Clumping, and nothing grows over holes. It sways in the GlobalWind, takes snow and rain from the Weather like leaves, and thins out with distance up to MaxDistance. It's never saved as parts and nothing collides with it.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
GrassLayer.Enabled: boolean
```

If false, it isn't drawn. True by default.

#### BladeHeight

```luau
GrassLayer.BladeHeight: number
```

How tall a tuft of grass stands, in units. Tussocks vary around it, and weeds, flower stalks and dead brush are sized from it. 1.4 by default.

#### BladeWidth

```luau
GrassLayer.BladeWidth: number
```

How wide a blade is at its foot, in units. 0.045 by default.

#### Density

```luau
GrassLayer.Density: number
```

Tufts a square unit where it grows fully (a tuft is several blades). Fewer are drawn far away, each one wider, so it costs about the same seen from anywhere. 12 by default.

#### Clumping

```luau
GrassLayer.Clumping: number
```

0 to 1: how much it gathers into thick patches with bare or thin ground between, ClumpSize units across. 0 is even all over. 0.45 by default.

#### ClumpSize

```luau
GrassLayer.ClumpSize: number
```

Units across its patches. 6 by default.

#### Lean

```luau
GrassLayer.Lean: number
```

0 to 1: how far blades lean out from the middle of their tuft. 0.45 by default.

#### Curvature

```luau
GrassLayer.Curvature: number
```

0 to 1: how much blades bend over along their length. 0.5 by default.

#### WindResponse

```luau
GrassLayer.WindResponse: number
```

How far it gives in the World's GlobalWind: 1 is grass, 0 stands still. 1 by default.

#### RootColor

```luau
GrassLayer.RootColor: Color
```

The color of blades at their foot.

#### TipColor

```luau
GrassLayer.TipColor: Color
```

The color of blades at their tips.

#### DryColor

```luau
GrassLayer.DryColor: Color
```

The color of dry and dead blades, and of dead brush.

#### Saturation

```luau
GrassLayer.Saturation: number
```

How strong its colors are: 1 as picked, 0 gray, up to 2 (dry blades and flowers change less). 0.85 by default, which tones grass down to sit with the rest of a scene.

#### Brightness

```luau
GrassLayer.Brightness: number
```

How bright its colors are: 1 as picked, the default.

#### ColorVariation

```luau
GrassLayer.ColorVariation: number
```

0 to 1: how much tufts' color differs from one to the next. 0.5 by default.

#### Dryness

```luau
GrassLayer.Dryness: number
```

0 to 1: how much of it has dried out, in patches. 0 is green all over, 1 straw. 0.15 by default.

#### Translucency

```luau
GrassLayer.Translucency: number
```

0 to 1: how much light comes through blades from behind. 0.35 by default.

#### Weeds

```luau
GrassLayer.Weeds: number
```

0 to 1: the share of tufts that are broad-leaved weeds (rosettes, docks and clover), gathered in loose patches. 0.08 by default.

#### Flowers

```luau
GrassLayer.Flowers: number
```

0 to 1: the share of tufts that are flowers on stalks, in drifts. 0.04 by default.

#### SeedHeads

```luau
GrassLayer.SeedHeads: number
```

0 to 1: the share of tufts that are grasses gone to seed, with nodding heads. 0.04 by default.

#### DeadBrush

```luau
GrassLayer.DeadBrush: number
```

0 to 1: the share of tufts that are dead twigs and stems, more where it's dry. 0.04 by default.

#### FlowerColor

```luau
GrassLayer.FlowerColor: Color
```

The color of some of its flowers; others are white or yellow.

#### Lawn

```luau
GrassLayer.Lawn: number
```

0 to 1: how much of it grows as a mown lawn wherever it grows: fine upright blades cut to one height (BladeHeight), close and even, no weeds, flowers or seed heads. The Lawn grass kind sets 1. 0 by default.

#### MowingStripes

```luau
GrassLayer.MowingStripes: boolean
```

Where the grass is mown short enough to be a lawn, whether the mower's passes show as stripes of lighter and darker green. Off by default.

#### StripeAngle

```luau
GrassLayer.StripeAngle: number
```

Which way the mowing stripes run, in degrees from the world's X axis toward Z. 0 by default.

#### Layer

```luau
GrassLayer.Layer: string
```

The name of the Terrain's TerrainLayer it grows on, thinning out where that layer is painted less than LayerThreshold. Empty (the default) grows on the whole terrain.

#### LayerThreshold

```luau
GrassLayer.LayerThreshold: number
```

0 to 1: how much of Layer the ground needs for it to grow fully; it thins out over the 0.2 below. 0.3 by default.

#### MaxSlope

```luau
GrassLayer.MaxSlope: number
```

The steepest ground it grows on, in degrees. 40 by default.

#### SlopeFade

```luau
GrassLayer.SlopeFade: number
```

Degrees past MaxSlope over which it thins out. 8 by default.

#### Underwater

```luau
GrassLayer.Underwater: boolean
```

If true, it grows under the Terrain's water too. False by default.

#### PaintSlot

```luau
GrassLayer.PaintSlot: number
```

0 (the default) grows it over the whole Terrain by its rules. 1 to 8 grows it only where the Terrain Studio's Grass brush painted it, in that painted grass slot of the Terrain; the brush gives each grass type its own.

#### MaxDistance

```luau
GrassLayer.MaxDistance: number
```

How far from the camera it's drawn, in units. 200 by default.

#### Seed

```luau
GrassLayer.Seed: number
```

Changes where each tuft stands. The same Seed gives the same grass. 1 by default.

