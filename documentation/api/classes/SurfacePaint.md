---
description: "Paint on the part it's inside: its PaintLayers (up to 7, such as brick, plaster or moss) blended over the part's own look wherever they're painted, with soft edges."
---

# SurfacePaint

```luau
Instance.new("SurfacePaint")
```

Paint on the part it's inside: its PaintLayers (up to 7, such as brick, plaster or moss) blended over the part's own look wherever they're painted, with soft edges. In a floor plan wall (PlanWall) it paints the whole wall, every piece round its doors and windows, and stays as the plan makes them again. Paint it in the Scene view with the Paint Surfaces brush, or from a script with PaintAt, Fill and Clear. The paint is kept in units on the part's sides (Detail texels per unit), so even a plain wall gets fine detail, and resizing the part doesn't stretch it.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
SurfacePaint.Enabled: boolean
```

Whether its paint is drawn. False shows the part's own look again without losing the paint.

#### Detail

```luau
SurfacePaint.Detail: number
```

How fine the paint is: texels per unit (16 by default, 2 to 64). Changing it keeps what's painted, coarser or finer.

#### Data

```luau
SurfacePaint.Data: string
```

The paint itself, saved as text: how much of each PaintLayer covers each spot of the part. Paint it with the Paint Surfaces brush or PaintAt rather than by hand.

### Functions

#### PaintAt

```luau
SurfacePaint:PaintAt(position: Vector3, radius: number, layer: PaintLayer | number, strength: number?): boolean
```

Paints `layer` (one of its PaintLayers, or its number: 1 for the first, 0 for the part's own look back) round `position` in the world, `radius` units across from its middle, with `strength` 0 to 1 (1 if left out) and a soft edge. Paint goes round the part's edges but never through to its back. Returns whether anything changed; it's saved in Data.

#### Fill

```luau
SurfacePaint:Fill(layer: PaintLayer | number, amount: number?): boolean
```

Covers the whole part with `layer` (a PaintLayer or its number), by `amount` 0 to 1 (1 if left out). Returns whether anything changed.

#### Clear

```luau
SurfacePaint:Clear(layer: (PaintLayer | number)?): boolean
```

Takes `layer` (a PaintLayer or its number) off everywhere, or all the paint if left out, so the part's own look shows. Returns whether anything changed.

#### GetPaintAt

```luau
SurfacePaint:GetPaintAt(position: Vector3, layer: PaintLayer | number): number
```

How much of `layer` (a PaintLayer or its number; 0 for the part's own look) covers the part at `position` in the world, 0 to 1, on its side nearest that point.

