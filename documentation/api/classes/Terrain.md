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

Width (X), height range (Y) and length (Z) in units. Heights are stored as parts of the height range, so changing Y stretches the hills.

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
Terrain.WaterColor: Color
```

The color deep water shows.

#### WaterClarity

```luau
Terrain.WaterClarity: number
```

How many units of water light crosses before only about a third of what's under it still shows. Bigger is clearer.

#### WaveHeight

```luau
Terrain.WaveHeight: number
```

How high the biggest wave rises above the water's surface at rest, in units. With more WaveVariation the waves share it more evenly, and they calm where the water is shallow.

#### WaveLength

```luau
Terrain.WaveLength: number
```

How long the biggest wave is from crest to crest, in units.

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

#### SwellHeight

```luau
Terrain.SwellHeight: number
```

How high the long swell under the waves rises, in units (0 by default, none). Swell is what a storm far off sends: long, low, rounded waves from nearly one way that come in sets, a few big ones and then a lull. The waves ride on it, shallows calm it, and what floats with WavePhysics rides it too. About 0.5 to 2 for a coastal or open sea; none for a pond, a lake or a river.

#### SwellLength

```luau
Terrain.SwellLength: number
```

How long the swell's biggest wave is, crest to crest, in units (160 by default; 1 or more). Real swell is far longer than the wind's waves: 100 to 400 units.

#### SwellDirection

```luau
Terrain.SwellDirection: number
```

Which way the swell rolls, in degrees: 0 toward +X, 90 toward +Z. It needn't be the wind's way (WaveDirection): swell comes from where the storm was.

#### WaterTurbidity

```luau
Terrain.WaterTurbidity: number
```

0 to 1 (0 by default, none): how much silt, clay or algae the water holds. It scatters light, so the water clouds sooner (at 1 about a third of what's under it shows through a quarter of a unit) and takes TurbidityColor in place of WaterColor. About 0.2 for a muddy river.

#### TurbidityColor

```luau
Terrain.TurbidityColor: Color
```

The color of what the water holds (silt, clay or algae), which WaterTurbidity shows.

#### DepthTint

```luau
Terrain.DepthTint: number
```

0 to 1 (0 by default): how much what's seen through the water takes the water's color as it gets deeper. The water soaks up the colors WaterColor has least of fastest, so peat water turns what's under it amber and then black, and the sea turns it cyan. 0 darkens all colors alike.

#### Disturbance

```luau
Terrain.Disturbance: number
```

0 to 1 (0 by default, none): how often small rings spread here and there on the surface, as insects land, bubbles rise and drops fall from plants. Most seen on calm water.

#### FluidDensity

```luau
Terrain.FluidDensity: number
```

Its flood's and painted water's density, in the same units as parts' Density (1 by default, fresh water's; 0.01 to 100). A part less dense than it floats, a denser one sinks: Wood (0.35) floats high, Plastic (1.0) hovers, Metal (7.85) sinks. Salt water is about 1.03.

#### FluidDrag

```luau
Terrain.FluidDrag: number
```

How hard the water drags on what moves through it (1 by default, water's own; 0 none, more for mud). Everything that floats settles in about a second at 1. The water's current counts: what's still in a current is carried along.

#### FluidAngularDrag

```luau
Terrain.FluidAngularDrag: number
```

Spin lost a second on top of FluidDrag, by the share of a part under (1 by default; 0 or more): rolling resistance for balls.

#### WaterCurrent

```luau
Terrain.WaterCurrent: Vector3
```

How the water flows, in units a second (none by default): what's in it is carried along.

#### Buoyancy

```luau
Terrain.Buoyancy: boolean
```

Whether the water holds up what's in it (true by default). False makes it water to look at and swim in only.

#### Swimmable

```luau
Terrain.Swimmable: boolean
```

Whether characters swim in it (true by default). False lets them wade through, however deep.

#### WavePhysics

```luau
Terrain.WavePhysics: boolean
```

Whether what floats rides the drawn waves (false by default), the same on every device and the server; off, it floats on the surface at rest, which is cheaper and steadier, while the waves are still drawn.

### Functions

#### GetHeightAt

```luau
Terrain:GetHeightAt(position: Vector3): number?
```

The ground's height (world Y) under `position`'s X and Z, blended between samples as it's drawn and collided with. nil off the terrain or over a hole.

```lua
local ground = world.Terrain
local spot = Vector3.new(40, 0, -25)
local height = ground:GetHeightAt(spot)
if height then
	world.Chest:PivotTo(Transform.new(spot.X, height + 1, spot.Z))
end
```

#### GetNormalAt

```luau
Terrain:GetNormalAt(position: Vector3): Vector3?
```

The way the ground faces under `position`'s X and Z: one unit long, pointing up out of it. nil off the terrain or over a hole.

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

```lua
local ground = world.Terrain
local root = script.Parent:WaitForChild("HumanoidRootPart")
local layer = ground:GetMaterialAt(root.Position)
if layer and layer.Name == "Sand" then
	print("Footsteps on sand")
end
```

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

```lua
local ground = world.Terrain
local head = script.Parent:WaitForChild("Head")
while true do
	head.Parent.Avatar.WalkSpeed = if ground:IsUnderwater(head.Position) then 8 else 16
	task.wait(0.25)
end
```

#### ApplyWaterPreset

```luau
Terrain:ApplyWaterPreset(name: string): ()
```

Gives this Terrain's water (its flood and painted water) one of the editor's water presets (see GetWaterPresetNames): its WaterColor, WaterClarity, WaveHeight, WaveLength, WaveSpeed and WaveVariation, its SwellHeight and SwellLength with a SwellDirection turned from its WaveDirection (the seas have a swell; a lake and a river none), and a WaterCurrent along its WaveDirection (a River flows; the rest are still). The name ignores case and spaces.

#### GetWaterPresetNames

```luau
Terrain:GetWaterPresetNames(): { string }
```

The names ApplyWaterPreset takes: Calm Lake, Sheltered Harbor, River, Coastal Sea, Open Ocean, Stormy Ocean and Pond.

#### Raise

```luau
Terrain:Raise(position: Vector3, radius: number, units: number): ()
```

Raises the ground round `position` (its X and Z) by `units` at the middle, fading out to `radius` units away: one stamp of the Terrain Studio's Raise brush. A negative `units` lowers it. Edits from server Scripts reach every player; a ClientScript's stay on its device.

#### Lower

```luau
Terrain:Lower(position: Vector3, radius: number, units: number): ()
```

Lowers the ground round `position` by `units` at the middle, fading out to `radius` units away (the Terrain Studio's Lower brush).

```lua
-- A crater where the meteor lands.
local ground = world.Terrain
local at = world.Meteor.Position
ground:Lower(at, 12, 4)
ground:PaintMaterial(at, 10, "Rock")
ground:RemoveFoliage(at, 14)
```

#### Smooth

```luau
Terrain:Smooth(position: Vector3, radius: number, amount: number?): ()
```

Evens out bumps within `radius` units of `position`; `amount` from 0 to 1 (default 0.5) is how far, as the Terrain Studio's Smooth brush.

#### Flatten

```luau
Terrain:Flatten(position: Vector3, radius: number, height: number?, amount: number?): ()
```

Moves the ground within `radius` units of `position` toward world Y `height` (default `position`'s Y), all the way at the middle with `amount` 1 (the default), fading out to the edge.

#### PaintMaterial

```luau
Terrain:PaintMaterial(position: Vector3, radius: number, layer: TerrainLayer | string, amount: number?): ()
```

Paints TerrainLayer `layer` (the Instance or its name, one of the Terrain's first eight) within `radius` units of `position`; `amount` from 0 to 1 (default 1) is how much at the middle.

#### ErasePaint

```luau
Terrain:ErasePaint(position: Vector3, radius: number): ()
```

Takes paint away within `radius` units of `position`, back to the TerrainLayers' and Biomes' automatic rules.

#### CutHole

```luau
Terrain:CutHole(position: Vector3, radius: number): ()
```

Cuts the ground out within `radius` units of `position`, for a cave mouth or a pit: nothing is drawn or collided with there.

#### FillHole

```luau
Terrain:FillHole(position: Vector3, radius: number): ()
```

Fills holes back in within `radius` units of `position`.

#### SetWater

```luau
Terrain:SetWater(position: Vector3, radius: number, level: number?): ()
```

Fills water to world Y `level` (default `position`'s Y) within `radius` units of `position`, as the Terrain Studio's Water brush paints it.

#### RemoveWater

```luau
Terrain:RemoveWater(position: Vector3, radius: number): ()
```

Takes painted water away within `radius` units of `position`. The Terrain's own Water (below WaterLevel) is a property.

#### AddFoliage

```luau
Terrain:AddFoliage(source: string, position: Vector3, options: { Yaw: number?, Scale: number?, CanCollide: boolean?, Lean: number?, Sink: number?, CastShadow: boolean? }?): ()
```

Places one plant, prop or model on the ground under `position`: `source` is "plant:<name>", "prop:<name>" or a model's path, as in a ScatterRule's Models. `options` may set Yaw (degrees), Scale, CanCollide, Lean (0 to 1, toward the slope), Sink (units) and CastShadow.

```lua
local ground = world.Terrain
for i = 1, 10 do
	local at = Vector3.new(math.random(-50, 50), 0, math.random(-50, 50))
	ground:AddFoliage("plant:Bush", at, { Yaw = math.random(0, 359), Scale = 1 + math.random() })
end
```

#### RemoveFoliage

```luau
Terrain:RemoveFoliage(position: Vector3, radius: number): number
```

Removes the painted plants, props and models within `radius` units of `position` (not what ScatterRules place) and returns how many.

