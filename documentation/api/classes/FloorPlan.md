---
description: "A floor plan (world building): walls drawn from above as straight lines between corners, with doors, windows and rooms."
---

# FloorPlan

```luau
Instance.new("FloorPlan")
```

A floor plan (world building): walls drawn from above as straight lines between corners, with doors, windows and rooms. Put PlanWalls, PlanOpenings, PlanRooms, PlanStairs and a PlanRoof in it (or build them from a script with AddWalls and AddOpening; FindRoom, ToWorld and ToPlan find your way round it); it stands on its own flat ground at Position, turned round Y by Orientation, its walls running down through its floor. A FloorPlan inside it is the level above, whose floors leave a stairwell over its stairs. Walls whose ends meet share a corner, and walls join cleanly at any angle, where one ends on another (a T) and where two cross. In the editor, its Floor Plan panel draws walls corner by corner or a Room at a time, cuts doors and windows, and drags corners and walls; Bake keeps everything it made as parts.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
FloorPlan.Position: Vector3
```

Where the plan's ground is, in units: the top of its room floors, and the foot of its walls. Its walls, openings and rooms are placed from here.

#### Orientation

```luau
FloorPlan.Orientation: Vector3
```

Only its turn round Y (degrees) counts, so the plan stays level: the plan's X and Y turn with it.

#### WallHeight

```luau
FloorPlan.WallHeight: number
```

How tall its walls are, in units, unless a wall sets its own Height. 10 by default.

#### WallThickness

```luau
FloorPlan.WallThickness: number
```

How thick its walls are, in units, unless a wall sets its own Thickness. 1 by default.

#### WallMaterial

```luau
FloorPlan.WallMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What its walls are made of.

#### WallMaterialVariant

```luau
FloorPlan.WallMaterialVariant: string
```

A material file (a `.material.json`, as a part's MaterialVariant) its walls are drawn with instead of WallMaterial, tinted by WallColor. Empty for none. Dropping a material on a wall in the editor sets it.

#### WallColor

```luau
FloorPlan.WallColor: Color
```

Its walls' color.

#### TrimColor

```luau
FloorPlan.TrimColor: Color
```

The color of its door and window frames, baseboards and crowns.

#### TrimSheet

```luau
FloorPlan.TrimSheet: string
```

A trim layout (`.trim.json`, as the Hub's Trim Sheet Maker saves beside its texture) to draw its trims with: baseboards, crowns, door and window frames and window ledges each take their role's strip (baseboard, crown, casing, sill) of the sheet, running along them. Roles the sheet lacks keep TrimColor. Empty (the default) for none.

#### FloorThickness

```luau
FloorPlan.FloorThickness: number
```

How thick its rooms' floors and ceilings are, in units. 0 lays no floors or ceilings. 1 by default.

#### CanCollide

```luau
FloorPlan.CanCollide: boolean
```

If true (the default), its walls, frames and floors are solid.

#### Cladding

```luau
FloorPlan.Cladding: boolean
```

If true, its outside walls get a layer of CladdingMaterial on their outside faces: CladdingThickness of the wall's thickness (the wall stays WallThickness thick), cut round doors and windows and closed round the outside corners. Off by default.

#### CladdingMaterial

```luau
FloorPlan.CladdingMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

The cladding's material (Brick by default).

#### CladdingMaterialVariant

```luau
FloorPlan.CladdingMaterialVariant: string
```

A material file the cladding is drawn with instead of CladdingMaterial, tinted by CladdingColor. Empty for none.

#### CladdingColor

```luau
FloorPlan.CladdingColor: Color
```

The cladding's color.

#### CladdingThickness

```luau
FloorPlan.CladdingThickness: number
```

Units of the outside walls' thickness the cladding takes (0.3 by default; at most half the wall).

#### PlinthHeight

```luau
FloorPlan.PlinthHeight: number
```

How high up the outside walls a plinth (a base course of PlinthMaterial, standing a little proud) runs under the cladding, in units from the floor. 0 (the default) for none.

#### PlinthMaterial

```luau
FloorPlan.PlinthMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

The plinth's material (Granite by default).

#### PlinthColor

```luau
FloorPlan.PlinthColor: Color
```

The plinth's color.

#### Foundation

```luau
FloorPlan.Foundation: boolean
```

If true, a stem wall as thick as each outside wall runs down FoundationDepth below the floors onto a wider footing, mitered round the corners, so the house stands on it on a slope or set above the ground. Only the ground floor has one. False by default.

#### FoundationDepth

```luau
FloorPlan.FoundationDepth: number
```

How far below the floors' undersides the foundation reaches, in units (4 by default), at least: over terrain it reaches further down when the ground is lower (see FoundationBelowGround).

#### FoundationBelowGround

```luau
FloorPlan.FoundationBelowGround: number
```

How far below the lowest terrain under the house the foundation's footing goes, in units (2 by default), so on a slope no corner stands over a gap. Over no terrain, FoundationDepth alone counts.

#### FoundationMaterial

```luau
FloorPlan.FoundationMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the foundation is made of (Concrete by default).

#### FoundationColor

```luau
FloorPlan.FoundationColor: Color
```

The foundation's color.

#### Breakable

```luau
FloorPlan.Breakable: boolean
```

If true, in Play its glass shatters, its doors' leaves come off their hinges and its railings break when something hits them hard enough (false by default). What breaks stays broken on every player's screen until Play stops. An old Weathering over the plan weakens its wooden doors and railings.

#### OutsideFinish

```luau
FloorPlan.OutsideFinish: any
```

The finish on the outside faces of its outside walls (`PlanWallFinish`): Brick, LapSiding, BoardAndBatten, Fieldstone, Stucco, WoodShingles, Concrete, MetalCladding (the outside sheet), Ashlar, Ledgestone, ConcreteBlock, PaintedBrick, LimewashedBrick, Adobe, HalfTimber, Shiplap, TongueAndGroove, FishScaleShingles, Logs (more outside ones), Drywall, FloralWallpaper, GeometricWallpaper, Wainscoting, OldBrick, WoodPaneling, SubwayTile or VenetianPlaster (the inside sheet), laid into the wall at its real size and cut round doors and windows. Default and Plain leave the wall as it is (with its Cladding if that's on). A PlanWall's own OutsideFinish wins over it. The editor writes the finish's material file and maps into the project (assets/materials/finishes) the first time it's used.

#### OutsideFinishColor

```luau
FloorPlan.OutsideFinishColor: Color
```

The color the outside finish is tinted; white (the default) shows it as pictured. Lap siding and drywall are white, so this paints them.

#### InsideFinish

```luau
FloorPlan.InsideFinish: any
```

The finish on the inside faces of its walls (every face round a space the walls close, both sides of a wall between rooms): one of the PlanWallFinish items, as OutsideFinish. A PlanRoom's WallFinish and a PlanWall's InsideFinish win over it; Default and Plain leave the wall's own material and the rooms' paint.

#### InsideFinishColor

```luau
FloorPlan.InsideFinishColor: Color
```

The color the inside finish is tinted; white (the default) shows it as pictured.

#### TrimMaterialVariant

```luau
FloorPlan.TrimMaterialVariant: string
```

A material file (as a part's MaterialVariant) its door and window frames, casings, sills, baseboards and crowns are drawn with, as pictured, its grain running along each piece, instead of TrimColor's paint. A TrimSheet still wins where it has the role. The Floor Plan panel's Trim row sets it from the material picker. Empty (the default) for none.

#### SoffitVents

```luau
FloorPlan.SoffitVents: any
```

Vents in the boxed soffits under its roofs' eaves (`PlanSoffitVents`), porch roofs' too: None (the default), Strip (a slotted aluminium strip down the middle of each soffit, stopping short of its ends) or Grilles (a louvred grille about 40 cm long every 8 units). Only under eaves boxed in (a PlanRoof's Eaves Boxed).

### Functions

#### AddWalls

```luau
FloorPlan:AddWalls(corners: {Vector2}, closed: boolean?): {PlanWall}
```

Adds a PlanWall from each corner to the next (and from the last back to the first when `closed`), so walls meeting at a corner share it, and returns them. Rooms aren't added: put a PlanRoom in each space.

```lua
local plan = Instance.new("FloorPlan")
plan.Parent = world
local walls = plan:AddWalls({
	Vector2.new(0, 0), Vector2.new(20, 0), Vector2.new(20, 16), Vector2.new(0, 16),
}, true)
plan:AddOpening(walls[1], "French Doors", 10)
local room = Instance.new("PlanRoom")
room.Point = Vector2.new(10, 8)
room.Parent = plan
```

#### AddOpening

```luau
FloorPlan:AddOpening(wall: PlanWall, preset: string, offset: number): PlanOpening
```

Cuts a door, window or opening built as the Floor Plan panel's preset named `preset` ("Panel Door", "French Doors", "Casement", "Wide Opening"...) into `wall`, its middle `offset` units along it from its Start, and returns it. Errors for a preset that doesn't exist or a wall from another plan.

#### FindRoom

```luau
FloorPlan:FindRoom(point: Vector2): PlanRoom?
```

The PlanRoom whose space (the smallest the walls close round) `point` on the plan is in, or nil. With ToPlan, which room a character stands in.

```lua
local house = world.House
local character = game.Players.LocalPlayer.Character
local room = house:FindRoom(house:ToPlan(character:GetPivot().Position))
print(if room then "in the " .. room.Name else "outside")
```

#### ToWorld

```luau
FloorPlan:ToWorld(point: Vector2, up: number?): Vector3
```

Where `point` on the plan is in the world, `up` units above the plan's ground (0 if left out).

#### ToPlan

```luau
FloorPlan:ToPlan(position: Vector3): Vector2
```

Where `position` in the world is on the plan (X across, Y deep), whatever its height.

#### GetQuantities

```luau
FloorPlan:GetQuantities(unit: string?): {[string]: any}
```

How much the plan is made of (its levels inside it not included), in `unit` ("units" if left out; "mm", "cm" and "m" give meters, "in" inches, "ft" and "ft-in" feet): `walls` (length, height, thickness, grossArea, openingsArea, netArea, volume, material), `rooms` (floorArea, ceilingArea, perimeter, paintArea, baseboard, crown), `openings`, `stairs` (risers, riser, treads, landings, handrail), `railings`, `trims`, `wallTotals` by material, a door and window `schedule` (alike openings counted, with their names as marks) and `phaseTotals` (walls, openings, floor area and stairs added up by renovation phase: Existing, Demolish, New; each wall, room, opening, stair and railing also has its `phase`). The editor's Quantities panel shows the same figures.

```lua
local takeoff = world.House:GetQuantities("m")
for _, room in takeoff.rooms do
    print(room.name, room.floorArea, "m²")
end
for _, line in takeoff.schedule do
    print(line.count, "×", line.type, line.width, "by", line.height)
end
```

