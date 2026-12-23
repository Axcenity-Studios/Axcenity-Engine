---
description: "A Part that characters sit on."
---

# Seat

```luau
Instance.new("Seat")
```

A Part that characters sit on. A character that touches it while it's empty and not Disabled sits down: it's welded to the seat (so it rides along on a moving cart), plays its Animator's `Sit` state if there is one, and ignores move keys. Jump stands it up in front of the seat. Everything a Part has, and Occupant, Disabled and SeatOffset.

It also has every member of [Instance](Instance.md).

### Properties

#### Anchored

```luau
Seat.Anchored: boolean
```

If true, the part stays where it is. If false, it falls and collides with other parts.

#### Shape

```luau
Seat.Shape: EnumPartType | "Block" | "Ball" | "Cylinder" | "Wedge" | "Capsule" | "CornerWedge"
```

Block, Ball, Cylinder (along X), Wedge, Capsule (along X, with round ends) or CornerWedge (rising to a point over its back right corner).

#### Position

```luau
Seat.Position: Vector3
```

Where the part's center is, in units. Setting it on an unanchored part teleports it and stops it moving.

#### Orientation

```luau
Seat.Orientation: Vector3
```

Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.

#### Size

```luau
Seat.Size: Vector3
```

The part's size in units along X, Y and Z.

#### PivotOffset

```luau
Seat.PivotOffset: Transform
```

Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.

#### Color

```luau
Seat.Color: Color
```

The part's color.

#### Material

```luau
Seat.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

Plastic, Metal, Glass (see-through) or Neon (glows). Setting it resets Metalness and Roughness.

#### MaterialVariant

```luau
Seat.MaterialVariant: string
```

A material file in the project, such as "assets/materials/brick.material.json", drawn in place of Material, Metalness, Roughness and Emission; Color tints it and Transparency fades it. A SurfaceAppearance inside the part wins over it. Empty for none.

#### BlueprintTexture

```luau
Seat.BlueprintTexture: boolean
```

If true, a plain Plastic part is drawn in a prototype grid texture while editing, to build by. It never shows in Play or in a built game.

#### Metalness

```luau
Seat.Metalness: number
```

From 0 (not metal) to 1 (metal).

#### Roughness

```luau
Seat.Roughness: number
```

From 0 (mirror-smooth) to 1 (matte).

#### CastShadow

```luau
Seat.CastShadow: boolean
```

If false, the part casts no sun shadow. It's still shaded by other parts' shadows.

#### WeatherSurface

```luau
Seat.WeatherSurface: EnumWeatherSurface | "Auto" | "Interior" | "Exterior" | "SnowBank"
```

Whether rain and snow reach the part's own surface: `Enum.WeatherSurface.Auto` (the default) as the sky over it says, so a roof keeps them off; `Interior` never, so it stays dry and bare even in the open; `Exterior` always, so it gets wet and snowed on even under a roof; `SnowBank` as Exterior, and drawn only while snow lies, fading in as the snow comes (from a `Weather.SnowCover` of about 0.2, whole from 0.6), for a bank of snow heaped along a curb, round a tree or by a door that isn't there on a dry day. Only its own surface: what it shelters stays sheltered. The Weather paint brush sets it on what it touches.

#### TerrainBlend

```luau
Seat.TerrainBlend: number
```

How far up from the ground, in units, a Terrain the part stands in blends its own look over it: where the part meets the ground it takes the terrain's layers (grass, soil, rock, snow) and lighting, fading back to its own surface over this height with a ragged edge, so a rock, a wall or a post seems to grow out of the ground instead of standing on it. 0 (the default) blends nothing. Only a solid part that doesn't sway or move with a pose blends. The editor's Blend into Terrain sets it on what it levels the ground under.

#### Transparency

```luau
Seat.Transparency: number
```

From 0 (as solid as its material) to 1 (invisible).

#### CanCollide

```luau
Seat.CanCollide: boolean
```

If false, other parts pass through it. It still fires Touched. An unanchored part that can't collide falls through the floor.

#### WindAffected

```luau
Seat.WindAffected: boolean
```

If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.

#### EmissiveColor

```luau
Seat.EmissiveColor: Color
```

The color the part glows in when Emission is above 0.

#### Emission

```luau
Seat.Emission: number
```

How brightly the part glows in EmissiveColor: 0 is no glow, 1 as bright as a white surface in full light, higher values bloom.

#### TileSize

```luau
Seat.TileSize: number
```

Units one copy of a SurfaceAppearance's textures covers. 0 leaves the shape's own coordinates unscaled.

#### TextureRotation

```luau
Seat.TextureRotation: number
```

Turns whatever textures the part shows (its Material's, a MaterialVariant's or a SurfaceAppearance's), in degrees, on top of their own turn: `part.TextureRotation = 90` gives them a quarter turn.

#### TextureOffset

```luau
Seat.TextureOffset: Vector2
```

Slides whatever textures the part shows along their own U and V, in units (after TextureRotation), so the textures of parts laid side by side can meet without a seam: `part.TextureOffset = Vector2.new(2, 0)`.

#### CollisionGroup

```luau
Seat.CollisionGroup: string
```

The collision group it's in, `"Default"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.

#### CanQuery

```luau
Seat.CanQuery: boolean
```

If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.

#### CanTouch

```luau
Seat.CanTouch: boolean
```

If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.

#### Massless

```luau
Seat.Massless: boolean
```

If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.

#### CustomPhysicalProperties

```luau
Seat.CustomPhysicalProperties: PhysicalProperties?
```

Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for its Material's. Read `CurrentPhysicalProperties` for the ones in use.

#### AssemblyLinearVelocity

```luau
Seat.AssemblyLinearVelocity: Vector3
```

How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.

#### AssemblyAngularVelocity

```luau
Seat.AssemblyAngularVelocity: Vector3
```

How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.

#### LinearDrag

```luau
Seat.LinearDrag: number
```

Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.

#### AngularDrag

```luau
Seat.AngularDrag: number
```

Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.

#### RollingFriction

```luau
Seat.RollingFriction: number
```

Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.

#### Occupant

```luau
Seat.Occupant: Instance?
```

The character controller sitting on the seat, or nil. Read-only: `seat:Sit(controller)` sits one, and `controller.Sit = false` stands it up.

#### Disabled

```luau
Seat.Disabled: boolean
```

If true, characters that touch the seat don't sit on it. `seat:Sit(controller)` still works.

#### SeatOffset

```luau
Seat.SeatOffset: Instance?
```

An Attachment where a sitting character's feet go, or nil for the middle of the seat's top face.

#### Locked

```luau
Seat.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

#### Transform

```luau
Seat.Transform: Transform
```

Its Position and Orientation as one Transform. Setting it sets both; it isn't saved itself.

#### AssemblyMass

```luau
Seat.AssemblyMass: number
```

The mass of everything moving with it: the parts welded into its assembly, except Massless ones (a part alone keeps its own mass). Read-only.

#### AssemblyCenterOfMass

```luau
Seat.AssemblyCenterOfMass: Vector3
```

Where its mass is centered, in the world: the middle of a block or ball. Read-only.

#### AssemblyLinearMomentum

```luau
Seat.AssemblyLinearMomentum: Vector3
```

Its assembly's mass times its `AssemblyLinearVelocity`: how hard it is to stop. Read-only.

#### CurrentPhysicalProperties

```luau
Seat.CurrentPhysicalProperties: PhysicalProperties
```

The physical properties in use: `CustomPhysicalProperties`, or its Material's when that's nil. Read-only.

### Events

#### Touched

```luau
Seat.Touched: Signal
```

Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.

#### TouchEnded

```luau
Seat.TouchEnded: Signal
```

Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.

### Functions

#### UnionAsync

```luau
Seat:UnionAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Joins the part and `parts` into one solid and returns it as a new UnionPart (its Parent is nil), with this part's look and physics. CutterParts among `parts` are cut out. The work runs in the background and the script waits for it. Parts, MeshParts and unions can be mixed, imported models with holes included; each face keeps its part's look. Errors, saying why, if a part's model can't be loaded. `options.CollisionFidelity` sets the union's.

#### SubtractAsync

```luau
Seat:SubtractAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Cuts every one of `parts` out of the part and returns what's left as a new UnionPart (its Parent is nil), with this part's look and physics: a crater where a ball was. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or nothing is left. `options.CollisionFidelity` sets the union's.

#### IntersectAsync

```luau
Seat:IntersectAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Keeps only where the part and all of `parts` overlap, as a new UnionPart (its Parent is nil), with this part's look and physics. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or they don't overlap. `options.CollisionFidelity` sets the union's.

#### Sit

```luau
Seat:Sit(controller: Instance): ()
```

Sits `controller`'s character on the seat at its next step, even if the seat is Disabled. Whoever sat there stands up, and the character leaves any other seat.

#### GetConnectedParts

```luau
Seat:GetConnectedParts(recursive: boolean?): {Instance}
```

The part, then the parts welded to it by an enabled WeldConstraint; with `recursive` true, every part in its assembly.

#### GetRootPart

```luau
Seat:GetRootPart(): Instance
```

The root of its assembly: an anchored part if there is one, then one that isn't Massless, then the largest. A part alone is its own root.

#### GetPivot

```luau
Seat:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the centre of the box around its parts, unturned.

#### PivotTo

```luau
Seat:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

#### SetNetworkOwner

```luau
Seat:SetNetworkOwner(player: Instance?): ()
```

Scripts only (Phase 66): `player`'s device simulates this part's whole assembly from now on, so it responds at once for them, and the server sees what it does; nil gives it back to the server. An anchored part has no owner (an error). Scripts only.

#### GetNetworkOwner

```luau
Seat:GetNetworkOwner(): Instance?
```

Scripts only: the Player whose device simulates this part's assembly now, or nil for the server. An anchored part has no owner (an error). Scripts only.

#### SetNetworkOwnershipAuto

```luau
Seat:SetNetworkOwnershipAuto(): ()
```

Scripts only: the engine chooses who simulates this part's assembly: the player driving a VehicleSeat in it, else the nearest player within 40 units, else the server. Scripts only.

#### GetNetworkOwnershipAuto

```luau
Seat:GetNetworkOwnershipAuto(): boolean
```

Scripts only: true after SetNetworkOwnershipAuto, until SetNetworkOwner. Scripts only.

#### ApplyImpulse

```luau
Seat:ApplyImpulse(impulse: Vector3): ()
```

Pushes the part through its center of mass: its velocity changes by `impulse` divided by its assembly's mass (`AssemblyMass`, which is `GetMass()` for a part alone). Pushes in one frame add up. Anchored parts don't move.

#### ApplyImpulseAtPosition

```luau
Seat:ApplyImpulseAtPosition(impulse: Vector3, position: Vector3): ()
```

Pushes the part at `position` in the world: it speeds up as `ApplyImpulse` would, and an impulse off its center of mass also spins it.

#### ApplyAngularImpulse

```luau
Seat:ApplyAngularImpulse(impulse: Vector3): ()
```

Spins the part: its `AssemblyAngularVelocity` changes by `impulse` (radians a second times inertia) through its inertia.

#### ApplyForce

```luau
Seat:ApplyForce(force: Vector3, seconds: number?): ()
```

Pushes the part's assembly with `force` for `seconds` (one physics step, 1/60 s, if left out): its `AssemblyLinearVelocity` changes by force times time over its mass. To push steadily, call it every Update with that frame's time, or use a VectorForce.

#### ApplyTorque

```luau
Seat:ApplyTorque(torque: Vector3, seconds: number?): ()
```

Turns the part's assembly with `torque` for `seconds` (one physics step if left out): its `AssemblyAngularVelocity` changes by torque times time through its inertia. To turn steadily, call it every Update with that frame's time, or use a Torque.

#### GetMass

```luau
Seat:GetMass(): number
```

Its density times its volume: a 1×1×1 Plastic block weighs 1. MeshParts weigh their collision shape.

