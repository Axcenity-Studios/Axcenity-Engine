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

