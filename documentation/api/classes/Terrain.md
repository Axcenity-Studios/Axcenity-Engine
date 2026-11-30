---
description: "A landscape: a heightfield shaped in the editor's Terrain Studio, drawn with its TerrainLayers and colliding as its ground."
---

# Terrain

```luau
Instance.new("Terrain")
```

A landscape: a heightfield shaped in the editor's Terrain Studio, drawn with its TerrainLayers and colliding as its ground. Position is the middle of its footprint at the bottom of its height range; Size is its width, height range and length.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Terrain.Position: Vector3
```

The middle of the terrain's bottom: its lowest possible ground.

#### Size

```luau
Terrain.Size: Vector3
```

Width (X), height range (Y) and length (Z) in studs. Heights are stored as parts of the height range, so changing Y stretches the hills.

#### CastShadow

```luau
Terrain.CastShadow: boolean
```

Whether the terrain casts shadows.

#### CanCollide

```luau
Terrain.CanCollide: boolean
```

Whether parts and characters stand on the terrain.

#### DataFolder

```luau
Terrain.DataFolder: string
```

The project folder its heights and painted materials are saved in, such as "assets/terrain/Terrain". The editor picks it.

#### Water

```luau
Terrain.Water: boolean
```

Floods the terrain's hollows up to WaterLevel with water that has waves, foam and reflections.

#### WaterLevel

```luau
Terrain.WaterLevel: number
```

The world Y of the water's surface at rest. Ground below it is under water.

#### WaterColor

```luau
Terrain.WaterColor: Color3
```

The color deep water shows.

#### WaterClarity

```luau
Terrain.WaterClarity: number
```

How many studs of water light crosses before only about a third of what's under it still shows. Bigger is clearer.

#### WaveHeight

```luau
Terrain.WaveHeight: number
```

How high the biggest wave rises above the water's surface at rest, in studs. With more WaveVariation the waves share it more evenly, and they calm where the water is shallow.

#### WaveLength

```luau
Terrain.WaveLength: number
```

How long the biggest wave is from crest to crest, in studs.

#### WaveSpeed

```luau
Terrain.WaveSpeed: number
```

How fast the waves roll, as a share of how fast real waves of their length would. 0 stills them.

#### WaveDirection

```luau
Terrain.WaveDirection: number
```

Which way the waves roll, in degrees: 0 toward +X, 90 toward +Z.

#### WaveVariation

```luau
Terrain.WaveVariation: number
```

How much the waves differ from place to place, 0 to 1: 0 makes every crest alike and straight; more gathers them into drifting patches of higher and calmer water with bent crests.

### Functions

#### GetHeightAt

```luau
Terrain:GetHeightAt(position: Vector3): number?
```

The ground's height (world Y) under `position`'s X and Z, blended between samples as it's drawn and collided with. nil off the terrain or over a hole.

#### GetNormalAt

```luau
Terrain:GetNormalAt(position: Vector3): Vector3?
```

The way the ground faces under `position`'s X and Z: one stud long, pointing up out of it. nil off the terrain or over a hole.

#### GetSlopeAt

```luau
Terrain:GetSlopeAt(position: Vector3): number?
```

How steep the ground is under `position`'s X and Z, in degrees: 0 is flat, 90 a wall. The same slope TerrainLayer, Biome and ScatterRule conditions read. nil off the terrain or over a hole.

#### IsHoleAt

```luau
Terrain:IsHoleAt(position: Vector3): boolean
```

Whether the ground under `position`'s X and Z is cut out (the Terrain Studio's Holes tool). False off the terrain.

#### GetMaterialAt

```luau
Terrain:GetMaterialAt(position: Vector3): TerrainLayer?
```

The TerrainLayer covering the most of the ground at the sample nearest `position`'s X and Z, painted or placed by its automatic rule: such as a footstep sound's material. nil off the terrain or with no TerrainLayer.

#### GetMaterialWeightsAt

```luau
Terrain:GetMaterialWeightsAt(position: Vector3): { [TerrainLayer]: number }
```

How much of each TerrainLayer covers the ground at the sample nearest `position`'s X and Z, from 0 to 1 and adding up to 1, keyed by the layer. Layers with none there are left out; empty off the terrain.

#### GetBiomeAt

```luau
Terrain:GetBiomeAt(position: Vector3): Biome?
```

The Biome covering the most of the ground at the sample nearest `position`'s X and Z. nil off the terrain, or where no Biome is.

#### GetWaterLevelAt

```luau
Terrain:GetWaterLevelAt(position: Vector3): number?
```

The world Y of the water's surface at rest over the ground under `position`'s X and Z: water painted there, or the Terrain's own Water where the ground is below WaterLevel, whichever is higher. nil where there's no water (or off the terrain). Waves rise and fall up to WaveHeight about it.

#### IsUnderwater

```luau
Terrain:IsUnderwater(position: Vector3): boolean
```

Whether `position` is below the water's surface at rest there (GetWaterLevelAt), such as for a swimming check.

