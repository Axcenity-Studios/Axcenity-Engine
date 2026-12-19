---
description: "The service that holds the 3D world."
---

# World

```luau
game.World
```

The service that holds the 3D world. Parts inside it are drawn.

It also has every member of [Instance](Instance.md).

### Properties

#### GlobalWind

```luau
World.GlobalWind: Vector3
```

The wind everywhere, in units a second. It carries particles from emitters with WindAffectsDrag, pushes unanchored parts with WindAffected, carries Lighting's Clouds along (its level part), and blows the Weather's rain and snow.

#### Gravity

```luau
World.Gravity: number
```

How hard unanchored parts and the characters are pulled down, in units a second squared: 196.2 by default. Halve it and things fall slower and characters jump higher.

```lua
world.Gravity = 30 -- low gravity, like the moon
```

#### MaxSpawnedDecals

```luau
World.MaxSpawnedDecals: number
```

The most decals `world:SpawnDecal` keeps at once on each side: 200 by default. Past it, the oldest goes first.

#### PhysicsInterpolation

```luau
World.PhysicsInterpolation: boolean
```

On (the default), moving parts are drawn smoothly between physics steps, which run 60 times a second, so they don't move in steps on faster screens. What's drawn trails the simulation by under a step; scripts, touches and the network still see the stepped values. Off, parts are drawn where the last step left them.

#### StreamingEnabled

```luau
World.StreamingEnabled: boolean
```

On, each device only has what's near it (world streaming): joined players' devices are sent only what's within their radius, and the rest stays off the GPU. Off by default, so a project plays exactly as before.

#### StreamingMinRadius

```luau
World.StreamingMinRadius: number
```

Everything nearer than this many units is always loaded: 64 by default.

#### StreamingTargetRadius

```luau
World.StreamingTargetRadius: number
```

Things load out to this many units, as the network and the machine allow, and unload a bit past it: 1024 by default. Never less than StreamingMinRadius.

#### CurrentCamera

```luau
World.CurrentCamera: Camera
```

The camera the player sees through. Set it to a Camera object to look through that Camera (its `Viewpoint`), and to nil to go back to the player's own camera. ClientScripts only.

```lua
-- In a ClientScript.
local camera = world.CurrentCamera
camera.FieldOfView = 90
```

#### DistributedGameTime

```luau
World.DistributedGameTime: number
```

Seconds of game time elapsed since the session started. Read-only.

### Functions

#### GetWaterAt

```luau
World:GetWaterAt(position: Vector3): { Instance: Instance, Surface: number, Depth: number, Density: number, Current: Vector3, Buoyancy: boolean, Swimmable: boolean }?
```

The water `position` is under, or nil: a Terrain's flood or painted water, or a WaterVolume, as physics and swimming see it. Instance is the Terrain or WaterVolume, Surface the world Y of its surface straight above (at rest, or on its waves when its WavePhysics is on), Depth how far under it the point is, Density its FluidDensity, Current its WaterCurrent, and Buoyancy and Swimmable its switches. Where waters overlap, the one with the higher Priority, then the higher surface.

#### Raycast

```luau
World:Raycast(origin: Vector3, direction: Vector3, params: RaycastParams?): RaycastResult?
```

The first collider along `direction` from `origin`, or nil. The direction's length is how far the ray reaches. Hits sensors (`CanCollide` off) as well as solid parts and terrain, but not parts with `CanQuery` off. `params` (a `RaycastParams`) can pass by or keep to some parts, a collision group, or sensors. The result has Instance, Position, Normal and Distance.

```lua
local hit = world:Raycast(Vector3.new(0, 50, 0), Vector3.new(0, -100, 0))
if hit then
	print("Ground at", hit.Position, "on", hit.Instance.Name)
end
```

#### Spherecast

```luau
World:Spherecast(position: Vector3, radius: number, direction: Vector3, params: RaycastParams?): RaycastResult?
```

Sweeps a ball of `radius` from `position` along `direction` (its length is how far) and returns the first part it meets, as `Raycast` does, or nil. Parts it starts inside aren't hit.

#### Blockcast

```luau
World:Blockcast(cframe: Transform, size: Vector3, direction: Vector3, params: RaycastParams?): RaycastResult?
```

Sweeps a box of `size` placed at `cframe` along `direction` and returns the first part it meets, as `Raycast` does, or nil. Parts it starts inside aren't hit.

#### Shapecast

```luau
World:Shapecast(part: Instance, direction: Vector3, params: RaycastParams?): RaycastResult?
```

Sweeps `part`'s own shape from where it is along `direction` and returns the first other part it meets, as `Raycast` does, or nil. The part doesn't move.

#### GetPartBoundsInBox

```luau
World:GetPartBoundsInBox(cframe: Transform, size: Vector3, params: OverlapParams?): {Instance}
```

The parts whose bounding boxes overlap the box of `size` at `cframe`, in Explorer order. Terrain isn't listed.

#### GetPartBoundsInRadius

```luau
World:GetPartBoundsInRadius(position: Vector3, radius: number, params: OverlapParams?): {Instance}
```

The parts whose bounding boxes are within `radius` units of `position`, in Explorer order. Terrain isn't listed.

```lua
for _, part in world:GetPartBoundsInRadius(Vector3.new(0, 0, 0), 10) do
	print(part.Name, "is near the middle")
end
```

#### Blast

```luau
World:Blast(position: Vector3, radius: number, force: number): ()
```

A blast at `position` before the next physics step, `force` (mass times units a second) at its middle falling off to nothing `radius` units away. Every breakable part in reach takes it as a hit: a Progressive Fracture's pieces take that much damage and what breaks off is thrown away from the blast; a Shatter one shatters when `force` over its mass passes its Threshold. Then every loose part in reach is pushed away from it, at most 60 units a second. Fires Shattered on what first breaks. Draws and sounds nothing: add a ParticleEmitter and a Sound for the look.

#### GetPartsInPart

```luau
World:GetPartsInPart(part: Instance, params: OverlapParams?): {Instance}
```

The parts whose shapes overlap `part`'s, not counting it, in Explorer order: what's inside a trigger zone. Terrain isn't listed.

```lua
local zone = world.SafeZone
for _, part in world:GetPartsInPart(zone) do
	print(part.Name, "is in the safe zone")
end
```

#### SpawnDecal

```luau
World:SpawnDecal(texture: string, cframe: Transform, size: Vector3 | number, lifetime: number?): Instance
```

Places a ProjectedDecal of the picture `texture` (a project path, such as "assets/textures/hole.png") at `cframe`, facing its LookVector, `size` units (a Vector3: width, height, depth; or a number for a cube), and returns it. It fades out over the last second of `lifetime` seconds (10 if left out) and is then destroyed. Past the World's MaxSpawnedDecals, the oldest goes first. For bullet holes: `world:SpawnDecal("assets/textures/hole.png", Transform.lookAt(hit.Position, hit.Position + hit.Normal), 0.5, 20)`.

