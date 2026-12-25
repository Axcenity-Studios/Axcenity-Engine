---
description: "Inside a FloorPlan: a chimney at Point, up through the roof inside the walls or against the nearest wall outside them; outside the building it stands against the nearest wall from below the ground, wide at its base for a fireplace, with sloped shoulders narrowing to its stack."
---

# PlanChimney

```luau
Instance.new("PlanChimney")
```

Inside a FloorPlan: a chimney at Point, up through the roof inside the walls or against the nearest wall outside them; outside the building it stands against the nearest wall from below the ground, wide at its base for a fireplace, with sloped shoulders narrowing to its stack. Its top stands 3 ft over where it comes through the roof and 2 ft over any roof within 10 ft (plus ExtraHeight), with step flashing round it, a cricket on the high side of a wide one, a crown, Corbel courses and Pots or a Cap. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanChimney.Point: Vector2
```

Its middle, seen from above, on the plan (X across, Y deep, in units). Outside the building it stands against the outside of the nearest wall, from the ground up; inside, it comes up through the roof.

#### Width

```luau
PlanChimney.Width: number
```

How wide it is across its face, along the wall, in units (2.6, about 0.9 m, by default). An outside chimney's base is wider, for a fireplace.

#### Depth

```luau
PlanChimney.Depth: number
```

How deep it is from front to back, in units (1.8, about 0.6 m, by default).

#### ExtraHeight

```luau
PlanChimney.ExtraHeight: number
```

Units its top stands above the least it may: 3 ft over where it comes through the roof and 2 ft over any roof within 10 ft of it (0 by default).

#### Material

```luau
PlanChimney.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's built of: Brick by default (Slate, Cobblestone or Concrete for stone or stucco).

#### MaterialVariant

```luau
PlanChimney.MaterialVariant: string
```

A material file it's drawn with instead of Material. Empty for none.

#### Color

```luau
PlanChimney.Color: Color
```

Its color.

#### Corbel

```luau
PlanChimney.Corbel: boolean
```

Brick courses stepping out under its crown (on by default).

#### Pots

```luau
PlanChimney.Pots: number
```

How many clay chimney pots stand on its crown, 0 to 4 (2 by default). With none, the top of its flue tile shows.

#### Cap

```luau
PlanChimney.Cap: boolean
```

A metal rain cap over each flue (off by default).

#### Model

```luau
PlanChimney.Model: string
```

A model drawn as the part above the roof in place of its own stack (its flashing is still made). Empty for none.

