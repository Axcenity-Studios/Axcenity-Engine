---
description: "A measured line from Start to End, drawn Offset away from them and labelled with its length in the unit lengths are shown in, or its own Text."
---

# Dimension

```luau
Instance.new("Dimension")
```

A measured line from Start to End, drawn Offset away from them and labelled with its length in the unit lengths are shown in, or its own Text. The Measure tool's Keep as Dimensions makes them in an Annotations folder in the Workspace. Shown only while editing, never in a game.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
Dimension.Start: Vector3
```

Where the measured line starts, in the world.

#### End

```luau
Dimension.End: Vector3
```

Where the measured line ends, in the world.

#### Offset

```luau
Dimension.Offset: Vector3
```

How far the drawn line stands off the points it measures, in the world, so it doesn't sit on the surface.

#### Text

```luau
Dimension.Text: string
```

Drawn in place of the length when set.

#### Color

```luau
Dimension.Color: Color
```

The line's and label's colour.

