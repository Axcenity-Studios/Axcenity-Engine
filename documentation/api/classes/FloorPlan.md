---
description: "A floor plan (world building): walls drawn from above as straight lines between corners, with doors, windows and rooms."
---

# FloorPlan

```luau
Instance.new("FloorPlan")
```

A floor plan (world building): walls drawn from above as straight lines between corners, with doors, windows and rooms. Put PlanWalls, PlanOpenings, PlanRooms, PlanStairs and a PlanRoof in it; it stands on its own flat ground at Position, turned round Y by Orientation, its walls running down through its floor. A FloorPlan inside it is the level above, whose floors leave a stairwell over its stairs. Walls whose ends meet share a corner, and walls join cleanly at any angle, where one ends on another (a T) and where two cross. In the editor, its Floor Plan panel draws walls corner by corner or a Room at a time, cuts doors and windows, and drags corners and walls; Bake keeps everything it made as parts.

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

#### WallColor

```luau
FloorPlan.WallColor: Color
```

Its walls' color.

#### TrimColor

```luau
FloorPlan.TrimColor: Color
```

The color of its door and window frames.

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

