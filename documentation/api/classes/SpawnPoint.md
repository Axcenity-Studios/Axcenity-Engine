---
description: "A Part characters spawn on: a player's character goes on top of an Enabled SpawnPoint of their team's TeamColor (or a Neutral one when the team has none), chosen at random."
---

# SpawnPoint

```luau
Instance.new("SpawnPoint")
```

A Part characters spawn on: a player's character goes on top of an Enabled SpawnPoint of their team's TeamColor (or a Neutral one when the team has none), chosen at random. With none, it goes at the origin and Output warns. Anchored and 12 × 1 × 12 by default. Everything a Part has, and Enabled, Neutral, TeamColor and Duration.

It also has every member of [Instance](Instance.md).

### Properties

#### Anchored

```luau
SpawnPoint.Anchored: boolean
```

If true, the part stays where it is. If false, it falls and collides with other parts.

#### Shape

```luau
SpawnPoint.Shape: EnumPartType | "Block" | "Ball" | "Cylinder" | "Wedge" | "Capsule" | "CornerWedge"
```

Block, Ball, Cylinder (along X), Wedge, Capsule (along X, with round ends) or CornerWedge (rising to a point over its back right corner).

#### Position

```luau
SpawnPoint.Position: Vector3
```

Where the part's center is, in units. Setting it on an unanchored part teleports it and stops it moving.

#### Orientation

```luau
SpawnPoint.Orientation: Vector3
```

Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.

#### Size

```luau
SpawnPoint.Size: Vector3
```

The part's size in units along X, Y and Z.

#### PivotOffset

```luau
SpawnPoint.PivotOffset: Transform
```

Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.

#### Color

```luau
SpawnPoint.Color: Color
```

The part's color.

#### Material

```luau
SpawnPoint.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

Plastic, Metal, Glass (see-through) or Neon (glows). Setting it resets Metalness and Roughness.

#### MaterialVariant

```luau
SpawnPoint.MaterialVariant: string
```

A material file in the project, such as "assets/materials/brick.material.json", drawn in place of Material, Metalness, Roughness and Emission; Color tints it and Transparency fades it. A SurfaceAppearance inside the part wins over it. Empty for none.

#### BlueprintTexture

```luau
SpawnPoint.BlueprintTexture: boolean
```

If true, a plain Plastic part is drawn in a prototype grid texture while editing, to build by. It never shows in Play or in a built game.

#### Metalness

```luau
SpawnPoint.Metalness: number
```

From 0 (not metal) to 1 (metal).

#### Roughness

```luau
SpawnPoint.Roughness: number
```

From 0 (mirror-smooth) to 1 (matte).

#### CastShadow

```luau
SpawnPoint.CastShadow: boolean
```

If false, the part casts no sun shadow. It's still shaded by other parts' shadows.

#### WeatherSurface

```luau
SpawnPoint.WeatherSurface: EnumWeatherSurface | "Auto" | "Interior" | "Exterior" | "SnowBank"
```

Whether rain and snow reach the part's own surface: `Enum.WeatherSurface.Auto` (the default) as the sky over it says, so a roof keeps them off; `Interior` never, so it stays dry and bare even in the open; `Exterior` always, so it gets wet and snowed on even under a roof; `SnowBank` as Exterior, and drawn only while snow lies, fading in as the snow comes (from a `Weather.SnowCover` of about 0.2, whole from 0.6), for a bank of snow heaped along a curb, round a tree or by a door that isn't there on a dry day. Only its own surface: what it shelters stays sheltered. The Weather paint brush sets it on what it touches.

#### TerrainBlend

```luau
SpawnPoint.TerrainBlend: number
```

How far up from the ground, in units, a Terrain the part stands in blends its own look over it: where the part meets the ground it takes the terrain's layers (grass, soil, rock, snow) and lighting, fading back to its own surface over this height with a ragged edge, so a rock, a wall or a post seems to grow out of the ground instead of standing on it. 0 (the default) blends nothing. Only a solid part that doesn't sway or move with a pose blends. The editor's Blend into Terrain sets it on what it levels the ground under.

#### Transparency

```luau
SpawnPoint.Transparency: number
```

From 0 (as solid as its material) to 1 (invisible).

#### CanCollide

```luau
SpawnPoint.CanCollide: boolean
```

If false, other parts pass through it. It still fires Touched. An unanchored part that can't collide falls through the floor.

#### WindAffected

```luau
SpawnPoint.WindAffected: boolean
```

If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.

#### EmissiveColor

```luau
SpawnPoint.EmissiveColor: Color
```

The color the part glows in when Emission is above 0.

#### Emission

```luau
SpawnPoint.Emission: number
```

How brightly the part glows in EmissiveColor: 0 is no glow, 1 as bright as a white surface in full light, higher values bloom.

#### TileSize

```luau
SpawnPoint.TileSize: number
```

Units one copy of a SurfaceAppearance's textures covers. 0 leaves the shape's own coordinates unscaled.

#### TextureRotation

```luau
SpawnPoint.TextureRotation: number
```

Turns whatever textures the part shows (its Material's, a MaterialVariant's or a SurfaceAppearance's), in degrees, on top of their own turn: `part.TextureRotation = 90` gives them a quarter turn.

#### TextureOffset

```luau
SpawnPoint.TextureOffset: Vector2
```

Slides whatever textures the part shows along their own U and V, in units (after TextureRotation), so the textures of parts laid side by side can meet without a seam: `part.TextureOffset = Vector2.new(2, 0)`.

#### CollisionGroup

```luau
SpawnPoint.CollisionGroup: string
```

The collision group it's in, `"Default"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.

#### CanQuery

```luau
SpawnPoint.CanQuery: boolean
```

If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.

#### CanTouch

```luau
SpawnPoint.CanTouch: boolean
```

If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.

#### Massless

```luau
SpawnPoint.Massless: boolean
```

If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.

#### CustomPhysicalProperties

```luau
SpawnPoint.CustomPhysicalProperties: PhysicalProperties?
```

Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for its Material's. Read `CurrentPhysicalProperties` for the ones in use.

#### AssemblyLinearVelocity

```luau
SpawnPoint.AssemblyLinearVelocity: Vector3
```

How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.

#### AssemblyAngularVelocity

```luau
SpawnPoint.AssemblyAngularVelocity: Vector3
```

How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.

#### LinearDrag

```luau
SpawnPoint.LinearDrag: number
```

Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.

#### AngularDrag

```luau
SpawnPoint.AngularDrag: number
```

Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.

#### RollingFriction

```luau
SpawnPoint.RollingFriction: number
```

Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.

#### Enabled

```luau
SpawnPoint.Enabled: boolean
```

If false, nobody spawns here.

#### Neutral

```luau
SpawnPoint.Neutral: boolean
```

If true, any player can spawn here: neutral players, and players whose team has no enabled SpawnPoint of its own. If false, only players on the Team of its TeamColor.

#### TeamColor

```luau
SpawnPoint.TeamColor: Color
```

While Neutral is off, the players of the Team with this TeamColor spawn here.

#### Duration

```luau
SpawnPoint.Duration: number
```

Seconds a ForceField keeps a character spawned here from losing Health. 0 gives none.

#### Locked

```luau
SpawnPoint.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

#### Transform

```luau
SpawnPoint.Transform: Transform
```

Its Position and Orientation as one Transform. Setting it sets both; it isn't saved itself.

#### AssemblyMass

```luau
SpawnPoint.AssemblyMass: number
```

The mass of everything moving with it: the parts welded into its assembly, except Massless ones (a part alone keeps its own mass). Read-only.

#### AssemblyCenterOfMass

```luau
SpawnPoint.AssemblyCenterOfMass: Vector3
```

Where its mass is centered, in the world: the middle of a block or ball. Read-only.

#### AssemblyLinearMomentum

```luau
SpawnPoint.AssemblyLinearMomentum: Vector3
```

Its assembly's mass times its `AssemblyLinearVelocity`: how hard it is to stop. Read-only.

#### CurrentPhysicalProperties

```luau
SpawnPoint.CurrentPhysicalProperties: PhysicalProperties
```

The physical properties in use: `CustomPhysicalProperties`, or its Material's when that's nil. Read-only.

### Events

#### Touched

```luau
SpawnPoint.Touched: Signal
```

Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.

#### TouchEnded

```luau
SpawnPoint.TouchEnded: Signal
```

Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.

### Functions

#### UnionAsync

```luau
SpawnPoint:UnionAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Joins the part and `parts` into one solid and returns it as a new UnionPart (its Parent is nil), with this part's look and physics. CutterParts among `parts` are cut out. The work runs in the background and the script waits for it. Parts, MeshParts and unions can be mixed, imported models with holes included; each face keeps its part's look. Errors, saying why, if a part's model can't be loaded. `options.CollisionFidelity` sets the union's.

#### SubtractAsync

```luau
SpawnPoint:SubtractAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Cuts every one of `parts` out of the part and returns what's left as a new UnionPart (its Parent is nil), with this part's look and physics: a crater where a ball was. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or nothing is left. `options.CollisionFidelity` sets the union's.

#### IntersectAsync

```luau
SpawnPoint:IntersectAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Keeps only where the part and all of `parts` overlap, as a new UnionPart (its Parent is nil), with this part's look and physics. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or they don't overlap. `options.CollisionFidelity` sets the union's.

#### GetConnectedParts

```luau
SpawnPoint:GetConnectedParts(recursive: boolean?): {Instance}
```

The part, then the parts welded to it by an enabled WeldConstraint; with `recursive` true, every part in its assembly.

#### GetRootPart

```luau
SpawnPoint:GetRootPart(): Instance
```

The root of its assembly: an anchored part if there is one, then one that isn't Massless, then the largest. A part alone is its own root.

#### GetPivot

```luau
SpawnPoint:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the center of the box around its parts, unturned.

#### PivotTo

```luau
SpawnPoint:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

#### SetNetworkOwner

```luau
SpawnPoint:SetNetworkOwner(player: Instance?): ()
```

Scripts only (Phase 66): `player`'s device simulates this part's whole assembly from now on, so it responds at once for them, and the server sees what it does; nil gives it back to the server. An anchored part has no owner (an error). Scripts only.

#### GetNetworkOwner

```luau
SpawnPoint:GetNetworkOwner(): Instance?
```

Scripts only: the Player whose device simulates this part's assembly now, or nil for the server. An anchored part has no owner (an error). Scripts only.

#### SetNetworkOwnershipAuto

```luau
SpawnPoint:SetNetworkOwnershipAuto(): ()
```

Scripts only: the engine chooses who simulates this part's assembly: the player driving a VehicleSeat in it, else the nearest player within 40 units, else the server. Scripts only.

#### GetNetworkOwnershipAuto

```luau
SpawnPoint:GetNetworkOwnershipAuto(): boolean
```

Scripts only: true after SetNetworkOwnershipAuto, until SetNetworkOwner. Scripts only.

#### ApplyImpulse

```luau
SpawnPoint:ApplyImpulse(impulse: Vector3): ()
```

Pushes the part through its center of mass: its velocity changes by `impulse` divided by its assembly's mass (`AssemblyMass`, which is `GetMass()` for a part alone). Pushes in one frame add up. Anchored parts don't move.

#### ApplyImpulseAtPosition

```luau
SpawnPoint:ApplyImpulseAtPosition(impulse: Vector3, position: Vector3): ()
```

Pushes the part at `position` in the world: it speeds up as `ApplyImpulse` would, and an impulse off its center of mass also spins it.

#### ApplyAngularImpulse

```luau
SpawnPoint:ApplyAngularImpulse(impulse: Vector3): ()
```

Spins the part: its `AssemblyAngularVelocity` changes by `impulse` (radians a second times inertia) through its inertia.

#### ApplyForce

```luau
SpawnPoint:ApplyForce(force: Vector3, seconds: number?): ()
```

Pushes the part's assembly with `force` for `seconds` (one physics step, 1/60 s, if left out): its `AssemblyLinearVelocity` changes by force times time over its mass. To push steadily, call it every Update with that frame's time, or use a VectorForce.

#### ApplyTorque

```luau
SpawnPoint:ApplyTorque(torque: Vector3, seconds: number?): ()
```

Turns the part's assembly with `torque` for `seconds` (one physics step if left out): its `AssemblyAngularVelocity` changes by torque times time through its inertia. To turn steadily, call it every Update with that frame's time, or use a Torque.

#### GetMass

```luau
SpawnPoint:GetMass(): number
```

Its density times its volume: a 1×1×1 Plastic block weighs 1. MeshParts weigh their collision shape.

