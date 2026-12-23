---
description: "Inside a Path SketchProfile: one corner of the path, in order."
---

# SketchPoint

```luau
Instance.new("SketchPoint")
```

Inside a Path SketchProfile: one corner of the path, in order. Linear points are sharp; Auto and Free points curve (Free through its own Bezier handles).

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
SketchPoint.Position: Vector2
```

Where the corner is, in the sketch's units.

#### TangentMode

```luau
SketchPoint.TangentMode: EnumSplineTangentMode | "Auto" | "Linear" | "Free"
```

Linear (a sharp corner, straight lines to its neighbours), Auto (a smooth curve through it) or Free (a Bezier curve shaped by InTangent and OutTangent) (`SplineTangentMode`).

#### InTangent

```luau
SketchPoint.InTangent: Vector2
```

With TangentMode Free: the handle the curve arrives along, from Position.

#### OutTangent

```luau
SketchPoint.OutTangent: Vector2
```

With TangentMode Free: the handle the curve leaves along, from Position.

#### CornerRadius

```luau
SketchPoint.CornerRadius: number
```

Rounds the corner at the point by an arc of this radius, in units (a sketch fillet); 0 keeps it sharp.

#### Lock

```luau
SketchPoint.Lock: EnumSketchLock | "None" | "Horizontal" | "Vertical"
```

None, Horizontal or Vertical: keeps the stretch from this point to the next along the sketch's X or Y (`SketchLock`). The other points move to fit.

#### Length

```luau
SketchPoint.Length: number
```

Keeps the stretch from this point to the next this many units long; 0 for any length.

#### Fixed

```luau
SketchPoint.Fixed: boolean
```

Never moves this point to keep the path's constraints: the others move instead.

#### Formulas

```luau
SketchPoint.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

