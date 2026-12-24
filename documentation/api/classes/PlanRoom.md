---
description: "Inside a FloorPlan: a room, the smallest space the walls close round Point."
---

# PlanRoom

```luau
Instance.new("PlanRoom")
```

Inside a FloorPlan: a room, the smallest space the walls close round Point. It lays a floor there under the plan's ground (Floor), and a ceiling under the top of the walls if Ceiling is on, and can paint the walls' faces round it (PaintWalls) and trim them with a Baseboard and a Crown. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanRoom.Point: Vector2
```

A point inside the room on its FloorPlan, in units: the room is the smallest space the walls close round it. Where no walls close round it, it makes nothing.

#### Floor

```luau
PlanRoom.Floor: boolean
```

If true (the default), it lays a floor over the room, under the plan's ground.

#### FloorMaterial

```luau
PlanRoom.FloorMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What its floor is made of.

#### FloorMaterialVariant

```luau
PlanRoom.FloorMaterialVariant: string
```

A material file its floor is drawn with instead of FloorMaterial, tinted by FloorColor. Empty for none. Dropping a material on the floor in the editor sets it.

#### FloorColor

```luau
PlanRoom.FloorColor: Color
```

Its floor's color.

#### Ceiling

```luau
PlanRoom.Ceiling: boolean
```

If true, it lays a ceiling under the top of its walls.

#### CeilingColor

```luau
PlanRoom.CeilingColor: Color
```

Its ceiling's color.

#### PaintWalls

```luau
PlanRoom.PaintWalls: boolean
```

Paints the walls' faces round it in WallPaint, so each side of a wall can be its own color; the outside stays the plan's WallColor. The paint is drawn on the walls themselves, under any Surface Paint brushed onto them.

#### WallPaint

```luau
PlanRoom.WallPaint: Color
```

The color of its walls' paint, while PaintWalls is on.

#### Baseboard

```luau
PlanRoom.Baseboard: boolean
```

A trim 0.6 tall along the walls' feet round it, stopping at doors, in the plan's TrimColor.

#### Crown

```luau
PlanRoom.Crown: boolean
```

A moulding 0.4 tall along the walls' tops round it (under the ceiling), in the plan's TrimColor.

#### Roof

```luau
PlanRoom.Roof: Instance?
```

The PlanRoof of its own over it, such as a lower wing's, or nil for the plan's main roof. A roof that rooms name covers just those rooms (joined where they meet); the main roof, which no room names, leaves them out.

#### WallFinish

```luau
PlanRoom.WallFinish: any
```

The finish on its side of the walls round it (`PlanWallFinish`), so each side of a wall between two rooms can differ; Default (the default) takes the plan's InsideFinish, Plain leaves the walls bare. A wall's own InsideFinish wins over it. A finish covers the room's wall paint.

#### WallFinishColor

```luau
PlanRoom.WallFinishColor: Color
```

The color its wall finish is tinted; white (the default) shows it as pictured.

#### HasRoof

```luau
PlanRoom.HasRoof: boolean
```

If false, no roof covers it: a courtyard, a walled yard or a garden open to the sky inside the plan's walls. Its walls still stand; set Floor false too for bare ground.

#### LabelOffset

```luau
PlanRoom.LabelOffset: Vector2
```

Where its name and area sit in the Floor Plan panel's drawing, from the room's middle: (0, 0) is the middle. Dragging the label in the drawing sets it.

