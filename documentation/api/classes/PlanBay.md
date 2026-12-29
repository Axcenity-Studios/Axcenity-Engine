---
description: "Inside a FloorPlan: a bay window standing out from the outside of its Wall, Offset along it: Width across and Depth out, angled, square or bowed (Shape), with a window in each face."
---

# PlanBay

```luau
Instance.new("PlanBay")
```

Inside a FloorPlan: a bay window standing out from the outside of its Wall, Offset along it: Width across and Depth out, angled, square or bowed (Shape), with a window in each face. It stands on the ground or hangs off the wall on brackets (Base), under a hipped, bell-cast or flat roof of its own or up to the house's soffit (Roof). The wall is opened behind it, so the room runs into it, its floor and ceiling carried in; its walls take the house's cladding, finish and trim, and by default its windows and roofing match the house's. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanBay.Wall: Instance?
```

The PlanWall it stands out from, on the outside (on the side away from the room it closes; Flip: the other side). The wall is opened between its faces' insides, so the room runs into it.

#### Shape

```luau
PlanBay.Shape: any
```

How its faces stand (`PlanBayShape`): Angled (the default: a front and two sides turned SideAngle from the wall), Box (square sides) or Bow (Lights faces round a shallow curve, with short returns square to the wall so its end windows start at the wall).

#### Offset

```luau
PlanBay.Offset: number
```

Units along its wall from the wall's Start to its middle (kept on the wall).

#### Width

```luau
PlanBay.Width: number
```

Units across where it leaves the wall, outside its faces (8 by default), at most the wall's length.

#### Depth

```luau
PlanBay.Depth: number
```

Units out from the wall's face to its front (2 by default).

#### SideAngle

```luau
PlanBay.SideAngle: number
```

An angled bay's sides' turn from the wall, in degrees (45 by default).

#### Lights

```luau
PlanBay.Lights: number
```

A bow's windows round its curve, 3 to 9 (5 by default).

#### Base

```luau
PlanBay.Base: any
```

What it stands on (`PlanBayBase`): Ground (the default: its walls down to the ground and the room's floor carried into it), Brackets (hung off the wall at its sill, with a seat inside and brackets under it) or None (hung, a panelled base with nothing under it).

#### Panels

```luau
PlanBay.Panels: any
```

What its face under the sill shows (`PlanBayPanels`): Auto (the default: plain on a brick or stone wall, a moulding frame on each face elsewhere), None (plain), Moulding (a frame on each face with the wall's finish inside), or Painted (painted wood panels: a board in the trim's colour inside each frame).

#### Roof

```luau
PlanBay.Roof: any
```

Its roof (`PlanBayRoof`): Hip (the default: sloping up to the wall, flattened to fit under the house's eaves), Bell (a hip whose foot flares out flatter, as copper bells are), Flat, or None (its walls up to the house's soffit, closed with a flat head board).

#### RoofPitch

```luau
PlanBay.RoofPitch: number
```

Degrees its roof rises (30 by default); it comes down where that wouldn't fit under the eaves.

#### MatchHouseRoof

```luau
PlanBay.MatchHouseRoof: boolean
```

Roofed as the house's first PlanRoof is (on by default); off, in its own RoofCovering.

#### RoofCovering

```luau
PlanBay.RoofCovering: any
```

Its own roofing (`PlanRoofCovering`) when MatchHouseRoof is off. Metal ones get their standing seams; a bell's hips are rolled seams.

#### Knee

```luau
PlanBay.Knee: number
```

A hung bay's face under its windows' sill, in units (1.2 by default).

#### Sill

```luau
PlanBay.Sill: number
```

Units its windows' sill stands over the floor (2.5 by default).

#### WindowHeight

```luau
PlanBay.WindowHeight: number
```

Units tall its windows are (5 by default), kept under the eaves.

#### MatchHouseWindows

```luau
PlanBay.MatchHouseWindows: boolean
```

Its windows made as the house's nearest window is (on by default): its kind, panes, glass, grille and sash colour. Off, WindowType.

#### WindowType

```luau
PlanBay.WindowType: any
```

Its windows' kind (`PlanWindowType`) when MatchHouseWindows is off (DoubleHung by default). A face wider than a sash is made is split into two or three units, except for Fixed.

#### Flip

```luau
PlanBay.Flip: boolean
```

Out from the wall's other side (off by default).

