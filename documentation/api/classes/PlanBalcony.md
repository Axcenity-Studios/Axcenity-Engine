---
description: "Inside a FloorPlan: a balcony standing out from the outside of its Wall at the plan's floor, Offset along it: Width along the wall and Depth out."
---

# PlanBalcony

```luau
Instance.new("PlanBalcony")
```

Inside a FloorPlan: a balcony standing out from the outside of its Wall at the plan's floor, Offset along it: Width along the wall and Depth out. A cantilevered concrete slab with a drip groove under its edge, a deck hung on steel brackets, or a Juliet rail across the wall with no floor (Kind), railed round its open sides in one of the railing kit's styles (RailingStyle). Put a door in the wall behind it. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanBalcony.Wall: Instance?
```

The PlanWall it stands out from, on the outside (on the side away from the room the wall closes; Flip: the other side).

#### Kind

```luau
PlanBalcony.Kind: any
```

What it is (`PlanBalconyKind`): Slab (the default: a thin concrete slab out from the floor, 12 cm thick, its top a step below the floor inside, with a drip groove under its edge), Brackets (a deck of boards on a steel frame hung off the wall on brackets under it, see Brackets) or Juliet (no floor: a rail fixed into the reveal of the door behind it, or a little out from the wall where there's no opening).

#### Brackets

```luau
PlanBalcony.Brackets: any
```

A Brackets balcony's brackets (`PlanBalconyBrackets`): Welded (the default: triangles of square steel tube, an arm, a leg on a wall plate and a strut) or Scroll (wrought iron: an arm and a leg joined by a curved brace from the leg's foot out under the arm, curled up into it near the tip, and a little volute inside). Painted MetalColor.

#### Offset

```luau
PlanBalcony.Offset: number
```

Units along its wall from the wall's Start to its middle (kept on the wall).

#### Width

```luau
PlanBalcony.Width: number
```

Units along the wall (8 by default), at most the wall's length less its ends.

#### Depth

```luau
PlanBalcony.Depth: number
```

Units out from the wall's face (4 by default, 1.4 m); a Juliet rail stands 0.4 out whatever it is.

#### RailingStyle

```luau
PlanBalcony.RailingStyle: any
```

Its railing's style (`PlanRailingStyle`, Metal by default): any of the railing kit's, Porch, Turned and Modern in its Material.

#### RailingHeight

```luau
PlanBalcony.RailingHeight: number
```

Its railing's top over its floor (3 by default, 1.05 m).

#### Material

```luau
PlanBalcony.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

Its slab's or deck's material (Concrete by default), and a wood railing's.

#### MaterialVariant

```luau
PlanBalcony.MaterialVariant: string
```

A material file drawn instead of Material, or "" for none.

#### Color

```luau
PlanBalcony.Color: Color
```

Its slab's or deck's colour, and a wood railing's.

#### MetalColor

```luau
PlanBalcony.MetalColor: Color
```

Its metal railing's and brackets' paint (near black by default).

#### Flip

```luau
PlanBalcony.Flip: boolean
```

Stands out on the wall's other side.

