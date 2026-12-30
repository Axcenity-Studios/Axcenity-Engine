---
description: "A Part full of water to its top: drawn as water (WaterColor, the waves), and the water things float in and characters swim in, on every device and on the server."
---

# WaterVolume

```luau
Instance.new("WaterVolume")
```

A Part full of water to its top: drawn as water (WaterColor, the waves), and the water things float in and characters swim in, on every device and on the server. FluidDensity is the water's density in parts' units (1, fresh water's: Wood floats, Metal sinks, Plastic hovers), FluidDrag and FluidAngularDrag slow what moves in it, WaterCurrent makes it flow, Buoyancy and Swimmable switch floating and swimming off. Always a box, whatever its Shape; turned, it's full to its highest face. Where waters overlap the higher Priority wins (a Terrain's water is 0), then the higher surface. `workspace:GetWaterAt(position)` answers where the water is. Anchored and walked through (CanCollide off) by default. Everything a Part has, and the rest above.

It also has every member of [Instance](Instance.md).

### Properties

#### Anchored

```luau
WaterVolume.Anchored: boolean
```

If true, the part stays where it is. If false, it falls and collides with other parts.

#### Shape

```luau
WaterVolume.Shape: EnumPartType | "Block" | "Ball" | "Cylinder" | "Wedge" | "Capsule" | "CornerWedge"
```

Block, Ball, Cylinder (along X), Wedge, Capsule (along X, with round ends) or CornerWedge (rising to a point over its back right corner).

#### Position

```luau
WaterVolume.Position: Vector3
```

Where the part's center is, in units. Setting it on an unanchored part teleports it and stops it moving.

#### Orientation

```luau
WaterVolume.Orientation: Vector3
```

Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.

#### Size

```luau
WaterVolume.Size: Vector3
```

The part's size in units along X, Y and Z.

#### PivotOffset

```luau
WaterVolume.PivotOffset: Transform
```

Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.

#### Color

```luau
WaterVolume.Color: Color
```

The part's color.

#### Material

```luau
WaterVolume.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

Plastic, Metal, Glass (see-through) or Neon (glows). Setting it resets Metalness and Roughness.

#### MaterialVariant

```luau
WaterVolume.MaterialVariant: string
```

A material file in the project, such as "assets/materials/brick.material.json", drawn in place of Material, Metalness, Roughness and Emission; Color tints it and Transparency fades it. A SurfaceAppearance inside the part wins over it. Empty for none.

#### BlueprintTexture

```luau
WaterVolume.BlueprintTexture: boolean
```

If true, a plain Plastic part is drawn in a prototype grid texture while editing, to build by. It never shows in Play or in a built game.

#### Metalness

```luau
WaterVolume.Metalness: number
```

From 0 (not metal) to 1 (metal).

#### Roughness

```luau
WaterVolume.Roughness: number
```

From 0 (mirror-smooth) to 1 (matte).

#### CastShadow

```luau
WaterVolume.CastShadow: boolean
```

If false, the part casts no sun shadow. It's still shaded by other parts' shadows.

#### Transparency

```luau
WaterVolume.Transparency: number
```

From 0 (as solid as its material) to 1 (invisible).

#### CanCollide

```luau
WaterVolume.CanCollide: boolean
```

If false, other parts pass through it. It still fires Touched. An unanchored part that can't collide falls through the floor.

#### WindAffected

```luau
WaterVolume.WindAffected: boolean
```

If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.

#### EmissiveColor

```luau
WaterVolume.EmissiveColor: Color
```

The color the part glows in when Emission is above 0.

#### Emission

```luau
WaterVolume.Emission: number
```

How brightly the part glows in EmissiveColor: 0 is no glow, 1 as bright as a white surface in full light, higher values bloom.

#### TileSize

```luau
WaterVolume.TileSize: number
```

Units one copy of a SurfaceAppearance's textures covers. 0 leaves the shape's own coordinates unscaled.

#### TextureRotation

```luau
WaterVolume.TextureRotation: number
```

Turns whatever textures the part shows (its Material's, a MaterialVariant's or a SurfaceAppearance's), in degrees, on top of their own turn: `part.TextureRotation = 90` gives them a quarter turn.

#### TextureOffset

```luau
WaterVolume.TextureOffset: Vector2
```

Slides whatever textures the part shows along their own U and V, in units (after TextureRotation), so the textures of parts laid side by side can meet without a seam: `part.TextureOffset = Vector2.new(2, 0)`.

#### CollisionGroup

```luau
WaterVolume.CollisionGroup: string
```

The collision group it's in, `"Default"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.

#### CanQuery

```luau
WaterVolume.CanQuery: boolean
```

If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.

#### CanTouch

```luau
WaterVolume.CanTouch: boolean
```

If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.

#### Massless

```luau
WaterVolume.Massless: boolean
```

If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.

#### CustomPhysicalProperties

```luau
WaterVolume.CustomPhysicalProperties: PhysicalProperties?
```

Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for its Material's. Read `CurrentPhysicalProperties` for the ones in use.

#### AssemblyLinearVelocity

```luau
WaterVolume.AssemblyLinearVelocity: Vector3
```

How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.

#### AssemblyAngularVelocity

```luau
WaterVolume.AssemblyAngularVelocity: Vector3
```

How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.

#### LinearDrag

```luau
WaterVolume.LinearDrag: number
```

Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.

#### AngularDrag

```luau
WaterVolume.AngularDrag: number
```

Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.

#### RollingFriction

```luau
WaterVolume.RollingFriction: number
```

Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.

#### Enabled

```luau
WaterVolume.Enabled: boolean
```

If false, it holds no water: nothing floats or swims in it. It's still drawn.

#### WaterColor

```luau
WaterVolume.WaterColor: Color
```

The color deep water shows.

#### WaterClarity

```luau
WaterVolume.WaterClarity: number
```

How many units of water light crosses before only about a third of what's under it still shows. Bigger is clearer.

#### WaveHeight

```luau
WaterVolume.WaveHeight: number
```

How high the biggest wave rises above the water's surface at rest, in units. With more WaveVariation the waves share it more evenly, and they calm where the water is shallow.

#### WaveLength

```luau
WaterVolume.WaveLength: number
```

How long the biggest wave is from crest to crest, in units.

#### WaveSpeed

```luau
WaterVolume.WaveSpeed: number
```

How fast the waves roll, as a share of how fast real waves of their length would. 0 stills them.

#### WaveDirection

```luau
WaterVolume.WaveDirection: number
```

Which way the waves roll, in degrees: 0 toward +X, 90 toward +Z.

#### WaveVariation

```luau
WaterVolume.WaveVariation: number
```

How much the waves differ from place to place, 0 to 1: 0 makes every crest alike and straight; more gathers them into drifting patches of higher and calmer water with bent crests.

#### SwellHeight

```luau
WaterVolume.SwellHeight: number
```

How high the long swell under the waves rises, in units (0 by default, none). Swell is what a storm far off sends: long, low, rounded waves from nearly one way that come in sets, a few big ones and then a lull. The waves ride on it, shallows calm it, and what floats with WavePhysics rides it too. About 0.5 to 2 for a coastal or open sea; none for a pond, a lake or a river.

#### SwellLength

```luau
WaterVolume.SwellLength: number
```

How long the swell's biggest wave is, crest to crest, in units (160 by default; 1 or more). Real swell is far longer than the wind's waves: 100 to 400 units.

#### SwellDirection

```luau
WaterVolume.SwellDirection: number
```

Which way the swell rolls, in degrees: 0 toward +X, 90 toward +Z. It needn't be the wind's way (WaveDirection): swell comes from where the storm was.

#### WaterTurbidity

```luau
WaterVolume.WaterTurbidity: number
```

0 to 1 (0 by default, none): how much silt, clay or algae the water holds. It scatters light, so the water clouds sooner (at 1 about a third of what's under it shows through a quarter of a unit) and takes TurbidityColor in place of WaterColor. About 0.2 for a muddy river.

#### TurbidityColor

```luau
WaterVolume.TurbidityColor: Color
```

The color of what the water holds (silt, clay or algae), which WaterTurbidity shows.

#### DepthTint

```luau
WaterVolume.DepthTint: number
```

0 to 1 (0 by default): how much what's seen through the water takes the water's color as it gets deeper. The water soaks up the colors WaterColor has least of fastest, so peat water turns what's under it amber and then black, and the sea turns it cyan. 0 darkens all colors alike.

#### Disturbance

```luau
WaterVolume.Disturbance: number
```

0 to 1 (0 by default, none): how often small rings spread here and there on the surface, as insects land, bubbles rise and drops fall from plants. Most seen on calm water.

#### FluidDensity

```luau
WaterVolume.FluidDensity: number
```

The water's density, in the same units as parts' Density (1 by default, fresh water's; 0.01 to 100). A part less dense than it floats, a denser one sinks: Wood (0.35) floats high, Plastic (1.0) hovers, Metal (7.85) sinks. Salt water is about 1.03.

#### FluidDrag

```luau
WaterVolume.FluidDrag: number
```

How hard the water drags on what moves through it (1 by default, water's own; 0 none, more for mud). Everything that floats settles in about a second at 1. The water's current counts: what's still in a current is carried along.

#### FluidAngularDrag

```luau
WaterVolume.FluidAngularDrag: number
```

Spin lost a second on top of FluidDrag, by the share of a part under (1 by default; 0 or more): rolling resistance for balls.

#### WaterCurrent

```luau
WaterVolume.WaterCurrent: Vector3
```

How the water flows, in units a second (none by default): what's in it is carried along.

#### Buoyancy

```luau
WaterVolume.Buoyancy: boolean
```

Whether the water holds up what's in it (true by default). False makes it water to look at and swim in only.

#### Swimmable

```luau
WaterVolume.Swimmable: boolean
```

Whether characters swim in it (true by default). False lets them wade through, however deep.

#### WavePhysics

```luau
WaterVolume.WavePhysics: boolean
```

Whether what floats rides the drawn waves (false by default), the same on every device and the server; off, it floats on the surface at rest, which is cheaper and steadier, while the waves are still drawn.

#### Priority

```luau
WaterVolume.Priority: number
```

Where waters overlap, the one with the higher Priority wins (0 by default; a Terrain's water is 0); between equals, the higher surface.

#### Locked

```luau
WaterVolume.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

#### Transform

```luau
WaterVolume.Transform: Transform
```

Its Position and Orientation as one Transform. Setting it sets both; it isn't saved itself.

#### AssemblyMass

```luau
WaterVolume.AssemblyMass: number
```

The mass of everything moving with it: the parts welded into its assembly, except Massless ones (a part alone keeps its own mass). Read-only.

#### AssemblyCenterOfMass

```luau
WaterVolume.AssemblyCenterOfMass: Vector3
```

Where its mass is centered, in the world: the middle of a block or ball. Read-only.

#### AssemblyLinearMomentum

```luau
WaterVolume.AssemblyLinearMomentum: Vector3
```

Its assembly's mass times its `AssemblyLinearVelocity`: how hard it is to stop. Read-only.

#### CurrentPhysicalProperties

```luau
WaterVolume.CurrentPhysicalProperties: PhysicalProperties
```

The physical properties in use: `CustomPhysicalProperties`, or its Material's when that's nil. Read-only.

### Events

#### Touched

```luau
WaterVolume.Touched: Signal
```

Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.

#### TouchEnded

```luau
WaterVolume.TouchEnded: Signal
```

Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.

### Functions

#### UnionAsync

```luau
WaterVolume:UnionAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Joins the part and `parts` into one solid and returns it as a new UnionPart (its Parent is nil), with this part's look and physics. CutterParts among `parts` are cut out. The work runs in the background and the script waits for it. Parts, MeshParts and unions can be mixed, imported models with holes included; each face keeps its part's look. Errors, saying why, if a part's model can't be loaded. `options.CollisionFidelity` sets the union's.

#### SubtractAsync

```luau
WaterVolume:SubtractAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Cuts every one of `parts` out of the part and returns what's left as a new UnionPart (its Parent is nil), with this part's look and physics: a crater where a ball was. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or nothing is left. `options.CollisionFidelity` sets the union's.

#### IntersectAsync

```luau
WaterVolume:IntersectAsync(parts: {Instance}, options: {[string]: any}?): UnionPart
```

Keeps only where the part and all of `parts` overlap, as a new UnionPart (its Parent is nil), with this part's look and physics. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or they don't overlap. `options.CollisionFidelity` sets the union's.

#### GetConnectedParts

```luau
WaterVolume:GetConnectedParts(recursive: boolean?): {Instance}
```

The part, then the parts welded to it by an enabled WeldConstraint; with `recursive` true, every part in its assembly.

#### GetRootPart

```luau
WaterVolume:GetRootPart(): Instance
```

The root of its assembly: an anchored part if there is one, then one that isn't Massless, then the largest. A part alone is its own root.

#### GetPivot

```luau
WaterVolume:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the center of the box around its parts, unturned.

#### PivotTo

```luau
WaterVolume:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

#### SetNetworkOwner

```luau
WaterVolume:SetNetworkOwner(player: Instance?): ()
```

Scripts only (Phase 66): `player`'s device simulates this part's whole assembly from now on, so it responds at once for them, and the server sees what it does; nil gives it back to the server. An anchored part has no owner (an error). Scripts only.

#### GetNetworkOwner

```luau
WaterVolume:GetNetworkOwner(): Instance?
```

Scripts only: the Player whose device simulates this part's assembly now, or nil for the server. An anchored part has no owner (an error). Scripts only.

#### SetNetworkOwnershipAuto

```luau
WaterVolume:SetNetworkOwnershipAuto(): ()
```

Scripts only: the engine chooses who simulates this part's assembly: the player driving a VehicleSeat in it, else the nearest player within 40 units, else the server. Scripts only.

#### GetNetworkOwnershipAuto

```luau
WaterVolume:GetNetworkOwnershipAuto(): boolean
```

Scripts only: true after SetNetworkOwnershipAuto, until SetNetworkOwner. Scripts only.

#### ApplyImpulse

```luau
WaterVolume:ApplyImpulse(impulse: Vector3): ()
```

Pushes the part through its center of mass: its velocity changes by `impulse` divided by its assembly's mass (`AssemblyMass`, which is `GetMass()` for a part alone). Pushes in one frame add up. Anchored parts don't move.

#### ApplyImpulseAtPosition

```luau
WaterVolume:ApplyImpulseAtPosition(impulse: Vector3, position: Vector3): ()
```

Pushes the part at `position` in the world: it speeds up as `ApplyImpulse` would, and an impulse off its center of mass also spins it.

#### ApplyAngularImpulse

```luau
WaterVolume:ApplyAngularImpulse(impulse: Vector3): ()
```

Spins the part: its `AssemblyAngularVelocity` changes by `impulse` (radians a second times inertia) through its inertia.

#### ApplyForce

```luau
WaterVolume:ApplyForce(force: Vector3, seconds: number?): ()
```

Pushes the part's assembly with `force` for `seconds` (one physics step, 1/60 s, if left out): its `AssemblyLinearVelocity` changes by force times time over its mass. To push steadily, call it every Update with that frame's time, or use a VectorForce.

#### ApplyTorque

```luau
WaterVolume:ApplyTorque(torque: Vector3, seconds: number?): ()
```

Turns the part's assembly with `torque` for `seconds` (one physics step if left out): its `AssemblyAngularVelocity` changes by torque times time through its inertia. To turn steadily, call it every Update with that frame's time, or use a Torque.

#### GetMass

```luau
WaterVolume:GetMass(): number
```

Its density times its volume: a 1×1×1 Plastic block weighs 1. MeshParts weigh their collision shape.

#### ApplyWaterPreset

```luau
WaterVolume:ApplyWaterPreset(name: string): ()
```

Gives this water one of the editor's water presets (see GetWaterPresetNames): its WaterColor, WaterClarity, WaveHeight, WaveLength, WaveSpeed and WaveVariation, its SwellHeight and SwellLength with a SwellDirection turned from its WaveDirection (the seas have a swell; a lake and a river none), and a WaterCurrent along its WaveDirection (a River flows; the rest are still). The name ignores case and spaces.

#### GetWaterPresetNames

```luau
WaterVolume:GetWaterPresetNames(): { string }
```

The names ApplyWaterPreset takes: Calm Lake, Sheltered Harbor, River, Coastal Sea, Open Ocean, Stormy Ocean and Pond.

