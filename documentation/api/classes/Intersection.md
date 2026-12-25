---
description: "What one road junction does differently from what its roads ask (roads): its crosswalks, stop lines, signs or signals, how round its corners are and which road has the way."
---

# Intersection

```luau
Instance.new("Intersection")
```

What one road junction does differently from what its roads ask (roads): its crosswalks, stop lines, signs or signals, how round its corners are and which road has the way. It sits inside one of the TerrainPaths that meet there, at the junction's middle (Position). Each setting left Automatic is as the roads make it, so deleting it puts the junction back. In the editor, click a junction in the Scene view to change it.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Intersection.Position: Vector3
```

The middle of the junction it changes, in units: the junction of the TerrainPath it's in nearest it, within a few road widths. The editor sets it when you click a junction and keeps it there when you move its roads.

#### Crosswalks

```luau
Intersection.Crosswalks: any
```

Zebra crossings on every way into the junction: `Enum.IntersectionChoice.Automatic` (the default: each road as its own Crosswalks says), `On` or `Off`.

#### StopLines

```luau
Intersection.StopLines: any
```

Stop lines where traffic stops at the junction: `Enum.IntersectionChoice.Automatic` (the default: each road as its own StopLines says, on roads with a centre line), `On` (also on roads without one) or `Off` (none, though traffic still stops there).

#### TurnArrows

```luau
Intersection.TurnArrows: any
```

Arrows painted in each lane coming into the junction, saying where it can go (left, straight on, right, or two of them): `Enum.IntersectionChoice.Automatic` (the default: where two or more lanes come in), `On` (every lane, one lane in too) or `Off`.

#### Control

```luau
Intersection.Control: any
```

What the junction is controlled by: `Enum.IntersectionControl.Automatic` (the default: the more of what its roads' JunctionControl asks for), `None` (the smaller roads give way, with nothing put up), `Yield` or `Stop` (a YIELD or STOP sign where each smaller road comes in), `AllWayStop` (every way in stops, with ALL WAY plaques) or `Signals` (a traffic signal over every way in).

#### CornerRadius

```luau
Intersection.CornerRadius: number
```

How round its corners are: their radius in units, or 0 (the default) for each pair of roads' own. A corner too big to fit between its roads is made as big as fits.

#### MainRoad

```luau
Intersection.MainRoad: Instance?
```

The TerrainPath that has the way through the junction: the others stop or give way to it. Empty (the default) for the biggest road, or every way stopping where the roads are alike.

