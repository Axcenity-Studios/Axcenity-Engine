---
description: "A Seat that drives the car it's welded into: the body made of every part welded to it, the chassis."
---

# VehicleSeat

```luau
Instance.new("VehicleSeat")
```

A Seat that drives the car it's welded into: the body made of every part welded to it, the chassis. While someone sits on it, the Move action sets Throttle and Steer, and the camera follows the car until they get out with Jump. The car rides on the VehicleWheels parented to its parts. Everything a Seat has, and MaxSpeed, Torque, TurnSpeed, SteerAngle, Throttle, Steer and HandBrake.

It also has every member of [Instance](Instance.md).

### Properties

#### Anchored

```luau
VehicleSeat.Anchored: boolean
```

If true, the part stays where it is. If false, it falls and collides with other parts.

#### Shape

```luau
VehicleSeat.Shape: EnumPartType | "Block" | "Ball" | "Cylinder" | "Wedge" | "Capsule" | "CornerWedge"
```

Block, Ball, Cylinder (along X), Wedge, Capsule (along X, with round ends) or CornerWedge (rising to a point over its back right corner).

#### Position

```luau
VehicleSeat.Position: Vector3
```

Where the part's center is, in units. Setting it on an unanchored part teleports it and stops it moving.

#### Orientation

```luau
VehicleSeat.Orientation: Vector3
```

Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.

#### Size

```luau
VehicleSeat.Size: Vector3
```

The part's size in units along X, Y and Z.

#### PivotOffset

```luau
VehicleSeat.PivotOffset: Transform
```

Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.

#### Color

```luau
VehicleSeat.Color: Color
```

The part's color.

#### Material

```luau
VehicleSeat.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

Plastic, Metal, Glass (see-through) or Neon (glows). Setting it resets Metalness and Roughness.

#### MaterialVariant

```luau
VehicleSeat.MaterialVariant: string
```

A material file in the project, such as "assets/materials/brick.material.json", drawn in place of Material, Metalness, Roughness and Emission; Color tints it and Transparency fades it. A SurfaceAppearance inside the part wins over it. Empty for none.

#### BlueprintTexture

```luau
VehicleSeat.BlueprintTexture: boolean
```

If true, a plain Plastic part is drawn in a prototype grid texture while editing, to build by. It never shows in Play or in a built game.

#### Metalness

```luau
VehicleSeat.Metalness: number
```

From 0 (not metal) to 1 (metal).

#### Roughness

```luau
VehicleSeat.Roughness: number
```

From 0 (mirror-smooth) to 1 (matte).

#### CastShadow

```luau
VehicleSeat.CastShadow: boolean
```

If false, the part casts no sun shadow. It's still shaded by other parts' shadows.

#### WeatherSurface

```luau
VehicleSeat.WeatherSurface: EnumWeatherSurface | "Auto" | "Interior" | "Exterior" | "SnowBank"
```

Whether rain and snow reach the part's own surface: `Enum.WeatherSurface.Auto` (the default) as the sky over it says, so a roof keeps them off; `Interior` never, so it stays dry and bare even in the open; `Exterior` always, so it gets wet and snowed on even under a roof; `SnowBank` as Exterior, and drawn only while snow lies, fading in as the snow comes (from a `Weather.SnowCover` of about 0.2, whole from 0.6), for a bank of snow heaped along a curb, round a tree or by a door that isn't there on a dry day. Only its own surface: what it shelters stays sheltered. The Weather paint brush sets it on what it touches.

#### TerrainBlend

```luau
VehicleSeat.TerrainBlend: number
```

How far up from the ground, in units, a Terrain the part stands in blends its own look over it: where the part meets the ground it takes the terrain's layers (grass, soil, rock, snow) and lighting, fading back to its own surface over this height with a ragged edge, so a rock, a wall or a post seems to grow out of the ground instead of standing on it. 0 (the default) blends nothing. Only a solid part that doesn't sway or move with a pose blends. The editor's Blend into Terrain sets it on what it levels the ground under.

#### Transparency

```luau
VehicleSeat.Transparency: number
```

From 0 (as solid as its material) to 1 (invisible).

#### CanCollide

```luau
VehicleSeat.CanCollide: boolean
```

If false, other parts pass through it. It still fires Touched. An unanchored part that can't collide falls through the floor.

#### WindAffected

```luau
VehicleSeat.WindAffected: boolean
```

If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.

#### EmissiveColor

```luau
VehicleSeat.EmissiveColor: Color
```

The color the part glows in when Emission is above 0.

#### Emission

```luau
VehicleSeat.Emission: number
```

How brightly the part glows in EmissiveColor: 0 is no glow, 1 as bright as a white surface in full light, higher values bloom.

#### TileSize

```luau
VehicleSeat.TileSize: number
```

Units one copy of a SurfaceAppearance's textures covers. 0 leaves the shape's own coordinates unscaled.

#### TextureRotation

```luau
VehicleSeat.TextureRotation: number
```

Turns whatever textures the part shows (its Material's, a MaterialVariant's or a SurfaceAppearance's), in degrees, on top of their own turn: `part.TextureRotation = 90` gives them a quarter turn.

#### TextureOffset

```luau
VehicleSeat.TextureOffset: Vector2
```

Slides whatever textures the part shows along their own U and V, in units (after TextureRotation), so the textures of parts laid side by side can meet without a seam: `part.TextureOffset = Vector2.new(2, 0)`.

#### CollisionGroup

```luau
VehicleSeat.CollisionGroup: string
```

The collision group it's in, `"Default"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.

#### CanQuery

```luau
VehicleSeat.CanQuery: boolean
```

If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.

#### CanTouch

```luau
VehicleSeat.CanTouch: boolean
```

If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.

#### Massless

```luau
VehicleSeat.Massless: boolean
```

If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.

#### CustomPhysicalProperties

```luau
VehicleSeat.CustomPhysicalProperties: PhysicalProperties?
```

Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for its Material's. Read `CurrentPhysicalProperties` for the ones in use.

#### AssemblyLinearVelocity

```luau
VehicleSeat.AssemblyLinearVelocity: Vector3
```

How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.

#### AssemblyAngularVelocity

```luau
VehicleSeat.AssemblyAngularVelocity: Vector3
```

How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.

#### LinearDrag

```luau
VehicleSeat.LinearDrag: number
```

Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.

#### AngularDrag

```luau
VehicleSeat.AngularDrag: number
```

Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.

#### RollingFriction

```luau
VehicleSeat.RollingFriction: number
```

Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.

#### Occupant

```luau
VehicleSeat.Occupant: Instance?
```

The character controller sitting on the seat, or nil. Read-only: `seat:Sit(controller)` sits one, and `controller.Sit = false` stands it up.

#### Disabled

```luau
VehicleSeat.Disabled: boolean
```

If true, characters that touch the seat don't sit on it. `seat:Sit(controller)` still works.

#### SeatOffset

```luau
VehicleSeat.SeatOffset: Instance?
```

An Attachment where a sitting character's feet go, or nil for the middle of the seat's top face.

#### MaxSpeed

```luau
VehicleSeat.MaxSpeed: number
```

Units a second the driven wheels stop pushing at. They push less the closer the car gets.

#### Torque

```luau
VehicleSeat.Torque: number
```

How hard the driven wheels push at full Throttle: units a second squared on flat ground, whatever the car weighs (in first gear at the engine's best, with Gears). At the default 80 a car climbs slopes up to about 24°.

#### TurnSpeed

```luau
VehicleSeat.TurnSpeed: number
```

Degrees a second the steering wheels turn toward where Steer points them.

#### SteerAngle

```luau
VehicleSeat.SteerAngle: number
```

Degrees the wheels with Steers on turn at full Steer.

#### Throttle

```luau
VehicleSeat.Throttle: number
```

-1 (full reverse) to 1 (full forward). While someone sits on the seat, the Move action sets it every frame (W and S, or a stick); scripts set it to drive an empty car. Getting out sets it to 0.

#### Steer

```luau
VehicleSeat.Steer: number
```

-1 (left) to 1 (right), set like Throttle (A and D, or a stick).

#### HandBrake

```luau
VehicleSeat.HandBrake: boolean
```

If true, the wheels with Brakes on hold the car still. An empty seat with no Throttle holds the car the same way; otherwise a car with no Throttle coasts, slowing a little.

#### VehiclePreset

```luau
VehicleSeat.VehiclePreset: string
```

How the car drives, in one choice: Classic (one steady push, as cars always drove), Car, Truck, Sports or OffRoad. Picking one writes MaxSpeed, Torque, TurnSpeed, SteerAngle, Gears, IdleRpm, RedlineRpm, Ackermann, SteerAtSpeed, AntiRoll, BodyRoll and BrakeStrength; picking the same one again keeps what was tuned after. Custom writes nothing.

#### Gears

```luau
VehicleSeat.Gears: number
```

Forward gears of the automatic gearbox, 0 for none. With gears, the engine runs between IdleRpm and RedlineRpm, the top gear reaches MaxSpeed at the redline, the gearbox shifts by the engine's speed, reverse is as short as first, and Torque is the push in first gear.

#### IdleRpm

```luau
VehicleSeat.IdleRpm: number
```

The engine's speed at rest, for the gearbox and Rpm.

#### RedlineRpm

```luau
VehicleSeat.RedlineRpm: number
```

The engine's most speed: the gearbox shifts up just under it, and the limiter stops the push at it.

#### Ackermann

```luau
VehicleSeat.Ackermann: number
```

0 to 1. At 1 each steering wheel turns round the same point on the line of the wheels that don't steer, so the inside wheel turns tighter, as a real steering axle does; at 0 both turn alike.

#### SteerAtSpeed

```luau
VehicleSeat.SteerAtSpeed: number
```

How much of SteerAngle is left at MaxSpeed (0 to 1): the faster the car, the less it steers, so it doesn't spin at speed. 1 steers fully at any speed.

#### AntiRoll

```luau
VehicleSeat.AntiRoll: number
```

How hard each axle's anti-roll bar (two wheels side by side) keeps the car level in a turn, like SuspensionStiffness. 0 for none.

#### BodyRoll

```luau
VehicleSeat.BodyRoll: number
```

0 to 1: how much the tires' sideways grip leans the car in a turn. 1 leans as much as it would; the default 0.1 barely.

#### BrakeStrength

```luau
VehicleSeat.BrakeStrength: number
```

Units a second squared the brakes slow the car when Throttle is against the way it rolls (S while going forward); once it has all but stopped, it reverses. 0: Throttle pushes back instead.

#### SteeringWheel

```luau
VehicleSeat.SteeringWheel: Instance?
```

A part in the cabin that turns as the car steers, as a steering wheel does: physics turns it round its own Z axis (point Z along the column, toward the driver) from where it was when the car started moving. Leave it unwelded and Anchored, as a VehicleWheel's WheelPart is. None for none.

#### SteeringRatio

```luau
VehicleSeat.SteeringRatio: number
```

How many times as far the SteeringWheel turns as the steering wheels do: about 14 in a car, so it turns about one and a quarter times each way at a SteerAngle of 30.

#### Speed

```luau
VehicleSeat.Speed: number
```

Read-only: units a second the car rolls forward (negative backward), written by physics every frame.

#### Gear

```luau
VehicleSeat.Gear: number
```

Read-only: the gear it's in, -1 reverse, 0 none, 1 and up forward (1 or -1 without Gears).

#### Rpm

```luau
VehicleSeat.Rpm: number
```

Read-only: the engine's speed, between IdleRpm and RedlineRpm, for a rev counter or an engine sound's PlaybackSpeed.

#### Locked

```luau
VehicleSeat.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

#### Transform

```luau
VehicleSeat.Transform: Transform
```

Its Position and Orientation as one Transform. Setting it sets both; it isn't saved itself.

#### AssemblyMass

```luau
VehicleSeat.AssemblyMass: number
```

The mass of everything moving with it: the parts welded into its assembly, except Massless ones (a part alone keeps its own mass). Read-only.

#### AssemblyCenterOfMass

```luau
VehicleSeat.AssemblyCenterOfMass: Vector3
```

Where its mass is centered, in the world: the middle of a block or ball. Read-only.

#### AssemblyLinearMomentum

```luau
VehicleSeat.AssemblyLinearMomentum: Vector3
```

Its assembly's mass times its `AssemblyLinearVelocity`: how hard it is to stop. Read-only.

#### CurrentPhysicalProperties

```luau
VehicleSeat.CurrentPhysicalProperties: PhysicalProperties
```

The physical properties in use: `CustomPhysicalProperties`, or its Material's when that's nil. Read-only.

### Events

#### Touched

```luau
VehicleSeat.Touched: Signal
```

Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.

#### TouchEnded

```luau
VehicleSeat.TouchEnded: Signal
```

Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.

### Functions

#### UnionAsync

```luau
VehicleSeat:UnionAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Joins the part and `parts` into one solid and returns it as a new UnionPart (its Parent is nil), with this part's look and physics. CutterParts among `parts` are cut out. The work runs in the background and the script waits for it. Parts, MeshParts and unions can be mixed, imported models with holes included; each face keeps its part's look. Errors, saying why, if a part's model can't be loaded. `options.CollisionFidelity` sets the union's.

#### SubtractAsync

```luau
VehicleSeat:SubtractAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Cuts every one of `parts` out of the part and returns what's left as a new UnionPart (its Parent is nil), with this part's look and physics: a crater where a ball was. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or nothing is left. `options.CollisionFidelity` sets the union's.

#### IntersectAsync

```luau
VehicleSeat:IntersectAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Keeps only where the part and all of `parts` overlap, as a new UnionPart (its Parent is nil), with this part's look and physics. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or they don't overlap. `options.CollisionFidelity` sets the union's.

#### Sit

```luau
VehicleSeat:Sit(controller: Instance): ()
```

Sits `controller`'s character on the seat at its next step, even if the seat is Disabled. Whoever sat there stands up, and the character leaves any other seat.

#### GetConnectedParts

```luau
VehicleSeat:GetConnectedParts(recursive: boolean?): {Instance}
```

The part, then the parts welded to it by an enabled WeldConstraint; with `recursive` true, every part in its assembly.

#### GetRootPart

```luau
VehicleSeat:GetRootPart(): Instance
```

The root of its assembly: an anchored part if there is one, then one that isn't Massless, then the largest. A part alone is its own root.

#### GetPivot

```luau
VehicleSeat:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the center of the box around its parts, unturned.

#### PivotTo

```luau
VehicleSeat:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

#### SetNetworkOwner

```luau
VehicleSeat:SetNetworkOwner(player: Instance?): ()
```

Scripts only (Phase 66): `player`'s device simulates this part's whole assembly from now on, so it responds at once for them, and the server sees what it does; nil gives it back to the server. An anchored part has no owner (an error). Scripts only.

#### GetNetworkOwner

```luau
VehicleSeat:GetNetworkOwner(): Instance?
```

Scripts only: the Player whose device simulates this part's assembly now, or nil for the server. An anchored part has no owner (an error). Scripts only.

#### SetNetworkOwnershipAuto

```luau
VehicleSeat:SetNetworkOwnershipAuto(): ()
```

Scripts only: the engine chooses who simulates this part's assembly: the player driving a VehicleSeat in it, else the nearest player within 40 units, else the server. Scripts only.

#### GetNetworkOwnershipAuto

```luau
VehicleSeat:GetNetworkOwnershipAuto(): boolean
```

Scripts only: true after SetNetworkOwnershipAuto, until SetNetworkOwner. Scripts only.

#### ApplyImpulse

```luau
VehicleSeat:ApplyImpulse(impulse: Vector3): ()
```

Pushes the part through its center of mass: its velocity changes by `impulse` divided by its assembly's mass (`AssemblyMass`, which is `GetMass()` for a part alone). Pushes in one frame add up. Anchored parts don't move.

#### ApplyImpulseAtPosition

```luau
VehicleSeat:ApplyImpulseAtPosition(impulse: Vector3, position: Vector3): ()
```

Pushes the part at `position` in the world: it speeds up as `ApplyImpulse` would, and an impulse off its center of mass also spins it.

#### ApplyAngularImpulse

```luau
VehicleSeat:ApplyAngularImpulse(impulse: Vector3): ()
```

Spins the part: its `AssemblyAngularVelocity` changes by `impulse` (radians a second times inertia) through its inertia.

#### ApplyForce

```luau
VehicleSeat:ApplyForce(force: Vector3, seconds: number?): ()
```

Pushes the part's assembly with `force` for `seconds` (one physics step, 1/60 s, if left out): its `AssemblyLinearVelocity` changes by force times time over its mass. To push steadily, call it every Update with that frame's time, or use a VectorForce.

#### ApplyTorque

```luau
VehicleSeat:ApplyTorque(torque: Vector3, seconds: number?): ()
```

Turns the part's assembly with `torque` for `seconds` (one physics step if left out): its `AssemblyAngularVelocity` changes by torque times time through its inertia. To turn steadily, call it every Update with that frame's time, or use a Torque.

#### GetMass

```luau
VehicleSeat:GetMass(): number
```

Its density times its volume: a 1×1×1 Plastic block weighs 1. MeshParts weigh their collision shape.

