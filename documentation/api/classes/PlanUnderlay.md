---
description: "Inside a FloorPlan: a 2D drawing, such as a DXF floor plan from a CAD program, laid faintly on the plan's ground to trace walls over."
---

# PlanUnderlay

```luau
Instance.new("PlanUnderlay")
```

Inside a FloorPlan: a 2D drawing, such as a DXF floor plan from a CAD program, laid faintly on the plan's ground to trace walls over. File names it in the project; Offset, Rotation and Scale place it on the plan; Opacity and HiddenLayers say what shows. Only the editor draws it (never a game), and wall corners snap to its lines while Snap is on. Floor Plan panel > Underlay imports one.

It also has every member of [Instance](Instance.md).

### Properties

#### File

```luau
PlanUnderlay.File: string
```

The drawing to trace over, a project file such as "assets/drawings/ground-floor.dxf" (a DXF floor plan). Empty for none.

#### Offset

```luau
PlanUnderlay.Offset: Vector2
```

Where the drawing's origin is on the plan (X across, Y deep, in units).

#### Rotation

```luau
PlanUnderlay.Rotation: number
```

Degrees the drawing is turned about its origin, counter-clockwise seen from above.

#### Scale

```luau
PlanUnderlay.Scale: number
```

Units per drawing unit: a drawing in millimeters is 0.002857 (1000 mm is 2.857 units).

#### Opacity

```luau
PlanUnderlay.Opacity: number
```

How strongly its lines show, from 0 (hidden) to 1 (0.6 by default).

#### HiddenLayers

```luau
PlanUnderlay.HiddenLayers: string
```

The drawing's layers left out, their names split at ";" (furniture, dimensions...).

#### Snap

```luau
PlanUnderlay.Snap: boolean
```

Wall corners snap to its lines' ends and along its lines (on by default).

