---
description: "Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall."
---

# PlanOpening

```luau
Instance.new("PlanOpening")
```

Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall. A door gets a frame and Leaves (solid with panels, or Glazed), hung on its Hinge side and standing Open into the room; a window gets a frame, glass split into PanesAcross by PanesUp panes and a ledge outside. The inside is the side its wall closes a room on, unless Flip. A Model stretches a model file over the hole instead. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanOpening.Wall: Instance?
```

The PlanWall it's cut into, in the same FloorPlan. With none, it cuts nothing.

#### Kind

```luau
PlanOpening.Kind: any
```

Door, Window (with a frame, sill and glass) or Opening (a plain hole).

#### Offset

```luau
PlanOpening.Offset: number
```

How far along its wall its middle is, in units from the wall's Start. Kept inside the wall.

#### Width

```luau
PlanOpening.Width: number
```

How wide its hole is, in units.

#### Height

```luau
PlanOpening.Height: number
```

How tall its hole is, in units, up to the top of its wall.

#### Sill

```luau
PlanOpening.Sill: number
```

How far above the floor its hole starts, in units. A door's is 0.

#### Leaves

```luau
PlanOpening.Leaves: number
```

A door's leaves: 0 for an open doorway, 1, or 2 for a pair hung from both sides.

#### Glazed

```luau
PlanOpening.Glazed: boolean
```

Whether a door's leaves have glass in them, split into PanesAcross by PanesUp panes, instead of solid wood with panels.

#### PanesAcross

```luau
PlanOpening.PanesAcross: number
```

How many panes of glass a window (or a glazed door leaf) is split into across, with bars between them.

#### PanesUp

```luau
PlanOpening.PanesUp: number
```

How many panes of glass a window (or a glazed door leaf) is split into up, with bars between them.

#### Hinge

```luau
PlanOpening.Hinge: any
```

Which side a single door leaf hangs on, seen from outside (the side it opens away from): Left or Right.

#### Open

```luau
PlanOpening.Open: number
```

Degrees a hinged door's leaves stand open, swung into the room, while it's shut (ajar): from 0 to 120. IsOpen swings them to SwingAngle.

#### Operation

```luau
PlanOpening.Operation: any
```

How a door opens (`PlanDoorOperation`): Hinged (the default) swings its leaves into the room; Sliding slides them along the wall's inside face, a pair's right leaf over its left like a patio door; RollUp rolls one curtain up into a box over the head, like a garage door.

#### IsOpen

```luau
PlanOpening.IsOpen: boolean
```

Whether a door is open. In Play it moves there over about a second on every device; set it from a server Script to open or close the door for everyone. Players' prompts toggle it unless it IsLocked.

#### SwingAngle

```luau
PlanOpening.SwingAngle: number
```

Degrees a hinged door's leaves swing to when IsOpen, into the room: from 0 to 120 (90 by default).

#### IsLocked

```luau
PlanOpening.IsLocked: boolean
```

A locked door's prompt says Locked and doesn't open or close it. Scripts can still set IsOpen.

#### Interactive

```luau
PlanOpening.Interactive: boolean
```

Whether players get a prompt in Play to open and close the door (true by default). Turn it off for doors only scripts move.

#### Flip

```luau
PlanOpening.Flip: boolean
```

Swaps its inside and outside: which way a door opens and which side a window's ledge is on. The inside is otherwise the side its wall closes a room on.

#### LeafColor

```luau
PlanOpening.LeafColor: Color
```

The colour of a door's leaves.

#### Model

```luau
PlanOpening.Model: string
```

A model file stretched over the opening (as wide and tall as it, as deep as the wall and frame, its front facing out) instead of the built-in frame, leaves and glass. Empty (the default) builds them from parts.

