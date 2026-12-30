---
description: "Ages what it's in: moss and damp near the ground and on what faces up, rust on metal, peeling paint and grime streaked down walls."
---

# Weathering

```luau
Instance.new("Weathering")
```

Ages what it's in: moss and damp near the ground and on what faces up, rust on metal, peeling paint and grime streaked down walls. Put it in a Model, Folder, FloorPlan or part for that alone, or in Lighting for the whole world; the nearest one wins.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
Weathering.Enabled: boolean
```

Ages what it's in (true by default). When false, nothing it covers is aged, even by a Weathering further out or in Lighting.

#### Age

```luau
Weathering.Age: number
```

How old and neglected it looks, from 0 (new) to 1 (long abandoned); 0.5 by default. Grime comes first, then damp, rust, moss and peeling paint.

#### Moss

```luau
Weathering.Moss: number
```

How much moss and lichen grows on tops, feet and damp, shaded spots, from 0 to 1 (0.6 by default). Stone and plaster take the most, metal hardly any.

#### Damp

```luau
Weathering.Damp: number
```

How much damp darkens walls rising from the ground, from 0 to 1 (0.6 by default).

#### Rust

```luau
Weathering.Rust: number
```

How much metal parts rust, from 0 to 1 (0.6 by default), with runs streaking down below the patches.

#### PeelingPaint

```luau
Weathering.PeelingPaint: number
```

How much paint flakes off painted (Plastic and Wood) parts, from 0 to 1 (0.5 by default), showing plaster or gray wood under it.

#### Grime

```luau
Weathering.Grime: number
```

How much dirt streaks down from tops, settles in corners and splashes up from the ground, from 0 to 1 (0.6 by default).

#### DampHeight

```luau
Weathering.DampHeight: number
```

How high damp rises from the ground, in units (3 by default, up to 50). The ground is the bottom of what it's in; from Lighting, each part's own foot.

#### Indoors

```luau
Weathering.Indoors: number
```

How much of each comes to what the weather can't reach, such as a room's walls, floor and trim, from 0 to 1 (0.2 by default). 1 ages the inside as much as the outside; the weather field says what's inside.

#### FollowsClimate

```luau
Weathering.FollowsClimate: boolean
```

If true (the default), a Climate grows more moss, damp and rust in a wet, mild year and less in a dry or frozen one.

#### Seed

```luau
Weathering.Seed: number
```

Moves where the patches fall, so two houses with the same settings don't look alike (0 by default).

