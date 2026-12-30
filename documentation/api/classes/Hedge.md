---
description: "Inside a Spline: a clipped hedge grown along the curve, Height tall and Width wide, its foot on the ground under it so it climbs a slope, full and closed at the spline's sharp corners and capped at its ends."
---

# Hedge

```luau
Instance.new("Hedge")
```

Inside a Spline: a clipped hedge grown along the curve, Height tall and Width wide, its foot on the ground under it so it climbs a slope, full and closed at the spline's sharp corners and capped at its ends. Its pieces are anchored MeshParts about 10 units long with simpler copies for distance, made again whenever the spline, its settings or the ground change and when the game starts; they're its children, but never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Look

```luau
Hedge.Look: any
```

Which clipped hedge it grows: Privet (the default: small glossy oval leaves), Boxwood (tiny round leaves, for low bed edges) or Yew (flat dark needles, for tall formal hedges).

#### Height

```luau
Hedge.Height: number
```

How tall it's clipped, in units, up from the ground under its spline. 5 (about 1.75 m) by default.

#### Width

```luau
Hedge.Width: number
```

How wide it's clipped, in units, across its spline. 2.5 (about 0.9 m) by default.

#### Seed

```luau
Hedge.Seed: number
```

The same seed grows the same leaves; another seed, other leaves on the same shape.

#### Growth

```luau
Hedge.Growth: number
```

How long since it was clipped, from 0 (just now: flat and tight) to 1 (a season's growth: lumpy, with shoots standing out). 0.3 by default.

#### Round

```luau
Hedge.Round: number
```

How round the top's long edges are, from 0 (sharp) to 1 (a half-round top). 0.12 by default: a few centimetres.

#### CanCollide

```luau
Hedge.CanCollide: boolean
```

If true (the default), its pieces block characters and loose parts.

#### CastShadow

```luau
Hedge.CastShadow: boolean
```

If true (the default), its pieces cast shadows.

