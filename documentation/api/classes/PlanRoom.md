---
description: "Inside a FloorPlan: a room, the smallest space the walls close round Point."
---

# PlanRoom

```luau
Instance.new("PlanRoom")
```

Inside a FloorPlan: a room, the smallest space the walls close round Point. It lays a floor there under the plan's ground (Floor), and a ceiling under the top of the walls if Ceiling is on. Its parts are made again on every device whenever the plan changes and are never saved.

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

