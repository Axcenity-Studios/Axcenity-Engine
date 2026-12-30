---
description: "Inside a Terrain: one material it's painted with (a tint, texture maps and tiling), and an optional rule that lays it down by height and slope."
---

# TerrainLayer

```luau
Instance.new("TerrainLayer")
```

Inside a Terrain: one material it's painted with (a tint, texture maps and tiling), and an optional rule that lays it down by height and slope.

It also has every member of [Instance](Instance.md).

### Properties

#### Color

```luau
TerrainLayer.Color: Color
```

Tints the layer's color map, or is its color without one.

#### ColorMap

```luau
TerrainLayer.ColorMap: string
```

The layer's color texture, relative to the project folder. Empty means none.

#### NormalMap

```luau
TerrainLayer.NormalMap: string
```

The layer's normal map. Empty means none.

#### RoughnessMap

```luau
TerrainLayer.RoughnessMap: string
```

The layer's roughness map. Empty means none.

#### MetalnessMap

```luau
TerrainLayer.MetalnessMap: string
```

The layer's metalness map. Empty means none.

#### AmbientOcclusionMap

```luau
TerrainLayer.AmbientOcclusionMap: string
```

The layer's ambient occlusion map. Empty means none.

#### HeightMap

```luau
TerrainLayer.HeightMap: string
```

The layer's height map: light is high. Where layers meet, the higher one shows through.

#### Metalness

```luau
TerrainLayer.Metalness: number
```

0 to 1: how metallic the layer is, without a metalness map.

#### Roughness

```luau
TerrainLayer.Roughness: number
```

0 to 1: how rough the layer is, without a roughness map.

#### NormalStrength

```luau
TerrainLayer.NormalStrength: number
```

Scales the normal map's bumps.

#### NormalMapDirectX

```luau
TerrainLayer.NormalMapDirectX: boolean
```

True for a DirectX-style normal map, whose green points down.

#### RoughnessChannel

```luau
TerrainLayer.RoughnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of RoughnessMap holds the roughness.

#### InvertRoughness

```luau
TerrainLayer.InvertRoughness: boolean
```

Reads RoughnessMap as smoothness (1 minus the value).

#### MetalnessChannel

```luau
TerrainLayer.MetalnessChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of MetalnessMap holds the metalness.

#### AmbientOcclusionChannel

```luau
TerrainLayer.AmbientOcclusionChannel: EnumTextureChannel | "Red" | "Green" | "Blue" | "Alpha"
```

Which channel of AmbientOcclusionMap holds the occlusion.

#### TileSize

```luau
TerrainLayer.TileSize: number
```

Units one copy of the textures covers.

#### TextureRotation

```luau
TerrainLayer.TextureRotation: number
```

Turns the textures seen from above, in degrees (Triplanar's sides stay upright).

#### Triplanar

```luau
TerrainLayer.Triplanar: boolean
```

Projects the textures from the sides too, so cliffs don't stretch them.

#### AntiTiling

```luau
TerrainLayer.AntiTiling: number
```

0 to 1: mixes in a larger, turned copy of the textures so repeats show less.

#### MacroVariation

```luau
TerrainLayer.MacroVariation: number
```

0 to 1: lets the layer's color, saturation and roughness drift in patches tens of units across, so a field isn't one flat tone.

#### ShoreWetness

```luau
TerrainLayer.ShoreWetness: number
```

How many units above the terrain's water (its flood and painted water) the layer stays wet, 0 by default. At 0 (with a white SubmergedColor) it is wet just at and under the water as the terrain's wettest layer is (a band of at most 0.15 units); a terrain with no layer set stays dry. Toward the water it darkens as it soaks, then turns shiny wet mud at the waterline; the edge is uneven and its hollows stay wet longest. It follows the ground and the water's level, the same from every camera.

#### SubmergedColor

```luau
TerrainLayer.SubmergedColor: Color
```

A tint the layer takes under the terrain's water, more of it deeper (algae, silt). White (the default) leaves it as it is.

#### HeightBlend

```luau
TerrainLayer.HeightBlend: number
```

0 to 1: how sharply layers meet where they have height maps.

#### ParallaxDepth

```luau
TerrainLayer.ParallaxDepth: number
```

Units the HeightMap's darkest point sits below its lightest, drawn as real depth: stones stand out of the ground and hide what's behind them as the camera moves (0 to 0.5; 0 keeps the layer flat). Needs a HeightMap; fades out past about 40 units.

#### RippleStrength

```luau
TerrainLayer.RippleStrength: number
```

How deep the wind ripples drawn over the layer are, 0 to 1 (0, the default, draws none). Small crests across the way the wind blew, gentle on its side and steeper away from it, at three sizes, bent, forking and broken up; none on faces steeper than RippleMaxSlope or sheltered from the wind. They fade out smoothly as they get too small to see. Suits sand, snow and beaches; about 0.3 to 0.5 for dry sand.

#### RippleScale

```luau
TerrainLayer.RippleScale: number
```

Units from one ripple crest to the next (0.02 to 50; 0.4, about 14 cm, by default). Finer ripples ride on them and broad swells under them.

#### RippleDirection

```luau
TerrainLayer.RippleDirection: number
```

The way the wind that made the ripples blew, in degrees around the up axis: 0 toward +X, 90 toward +Z (as the landscape generator's dune direction). The crests run across it. While the Workspace's GlobalWind blows and RippleFollowWind is on, the wind's own direction is used instead.

#### RippleFollowWind

```luau
TerrainLayer.RippleFollowWind: boolean
```

Whether the ripples turn to the way the Workspace's GlobalWind blows (on by default). Off, or in still air, RippleDirection sets their way.

#### RippleBreakup

```luau
TerrainLayer.RippleBreakup: number
```

How irregular the ripples are, 0 to 1: at 0 they run in even rows; higher, their crests wander, fork and end, and they fade away in patches.

#### RippleMaxSlope

```luau
TerrainLayer.RippleMaxSlope: number
```

Degrees from flat past which the ground holds no ripples (they thin out over the last 10 degrees): sand on a slip face slides instead.

#### AutoEnabled

```luau
TerrainLayer.AutoEnabled: boolean
```

Whether the layer lays itself down by its height and slope rule.

#### MinHeight

```luau
TerrainLayer.MinHeight: number
```

The rule's lowest height, in units above the terrain's bottom.

#### MaxHeight

```luau
TerrainLayer.MaxHeight: number
```

The rule's highest height, in units above the terrain's bottom.

#### HeightFade

```luau
TerrainLayer.HeightFade: number
```

Units over which the rule fades at its heights.

#### MinSlope

```luau
TerrainLayer.MinSlope: number
```

The rule's gentlest slope, in degrees from flat.

#### MaxSlope

```luau
TerrainLayer.MaxSlope: number
```

The rule's steepest slope, in degrees from flat.

#### SlopeFade

```luau
TerrainLayer.SlopeFade: number
```

Degrees over which the rule fades at its slopes.

#### MinWaterDistance

```luau
TerrainLayer.MinWaterDistance: number
```

The rule's nearest to the terrain's water (its flood and painted water), in units across the ground: above 0 keeps the layer back from the shore. 0 by default.

#### MaxWaterDistance

```luau
TerrainLayer.MaxWaterDistance: number
```

The rule's furthest from the terrain's water, in units across the ground (0 in it): mud along a lake's bank, wet sand by a river. 10000, the default, covers anywhere, with or without water.

#### WaterDistanceFade

```luau
TerrainLayer.WaterDistanceFade: number
```

Units over which the rule fades at MinWaterDistance and MaxWaterDistance. 2 by default.

#### RuleStrength

```luau
TerrainLayer.RuleStrength: number
```

0 to 1: how fully the layer covers where its rule holds.

#### RuleNoise

```luau
TerrainLayer.RuleNoise: number
```

0 to 1: breaks the rule's edges up with noise.

#### NoiseScale

```luau
TerrainLayer.NoiseScale: number
```

Units across the rule's noise patches.

