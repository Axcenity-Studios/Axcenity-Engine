---
description: "Inside a Sketch: one closed shape: a Rectangle (with round corners when CornerRadius is more than 0), Circle, Polygon, Slot or a Path through the SketchPoints inside it, straight or curved."
---

# SketchProfile

```luau
Instance.new("SketchProfile")
```

Inside a Sketch: one closed shape: a Rectangle (with round corners when CornerRadius is more than 0), Circle, Polygon, Slot or a Path through the SketchPoints inside it, straight or curved. Shapes inside others are holes.

It also has every member of [Instance](Instance.md).

### Properties

#### Shape

```luau
SketchProfile.Shape: EnumSketchShape | "Rectangle" | "Circle" | "Polygon" | "Slot" | "Path"
```

Rectangle, Circle, Polygon, Slot or Path (`SketchShape`). A Path's corners are the SketchPoints inside it, in order, closed back to the first.

#### Center

```luau
SketchProfile.Center: Vector2
```

The middle of a Rectangle, Circle, Polygon or Slot, in the sketch's units.

#### Size

```luau
SketchProfile.Size: Vector2
```

A Rectangle's width and depth, or a Slot's length (end to end) and width.

#### Radius

```luau
SketchProfile.Radius: number
```

A Circle's radius, or how far a Polygon's corners are from its middle.

#### Sides

```luau
SketchProfile.Sides: number
```

How many sides a Polygon has (3 to 64).

#### CornerRadius

```luau
SketchProfile.CornerRadius: number
```

How round a Rectangle's corners are, in units (0 for sharp).

#### Rotation

```luau
SketchProfile.Rotation: number
```

How far a Rectangle, Polygon or Slot is turned on the sketch, in degrees.

#### Formulas

```luau
SketchProfile.Formulas: string
```

Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.

