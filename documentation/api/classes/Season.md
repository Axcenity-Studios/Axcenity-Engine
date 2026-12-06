---
description: "Inside Lighting: the time of year."
---

# Season

```luau
Instance.new("Season")
```

Inside Lighting: the time of year. Through autumn a tree's leaves turn yellow, orange or red cluster by cluster and fall, until in winter only a few brown ones hang on; in spring they come in light and fresh. Low plants and grass dry to straw in late summer and autumn. Only trees with foliage data (Tree Studio's) drop their leaves; other leaves only change colour, and evergreen ones (needles, ivy, holly) neither. The first in Lighting is used; without one, or in the middle of Summer, nothing changes. Ray traced shadows, AO and GI still see the leaves that have fallen.

It also has every member of [Instance](Instance.md).

### Properties

#### Season

```luau
Season.Season: EnumSeason | "Spring" | "Summer" | "Autumn" | "Winter"
```

The time of year (`Enum.Season`): Spring, Summer (the default), Autumn or Winter.

#### Progress

```luau
Season.Progress: number
```

How far through the Season it is, from 0 (its start) to 1 (its end, where the next one starts); 0.5 by default. Leaves turn through autumn, are down by winter's middle and come back through spring.

#### Strength

```luau
Season.Strength: number
```

How much the time of year shows, from 0 (high summer whatever the Season says) to 1 (the default).

#### FollowsWeather

```luau
Season.FollowsWeather: boolean
```

When true (the default), snow lying on the world (a Weather's SnowCover, or snow that has settled) takes the trees toward deep winter as it settles: bare, the last leaves brown, low plants dry.

#### FollowsCalendar

```luau
Season.FollowsCalendar: boolean
```

When true (the default), the leaves follow Season and Progress (the calendar's look). When false, they show LeafColor, LeafFall, Dryness and Freshness instead; a Climate sets it false and drives them from its leaf year.

#### LeafColor

```luau
Season.LeafColor: number
```

How far deciduous trees' leaves have turned to their autumn colours, from 0 (green, the default) to 1, when FollowsCalendar is false. Each cluster turns at its own time; a species with an earlier `axcenity_season_shift` turns sooner.

#### LeafFall

```luau
Season.LeafFall: number
```

The share of deciduous trees' leaf clusters fallen, from 0 (the default) to 1, when FollowsCalendar is false.

#### Dryness

```luau
Season.Dryness: number
```

How dry low plants and grass are, from 0 (green, the default) to 1 (straw), when FollowsCalendar is false.

#### Freshness

```luau
Season.Freshness: number
```

How fresh leaves are, from 0 (the default) to 1 (spring's light yellow-green), when FollowsCalendar is false.

#### LeafLitter

```luau
Season.LeafLitter: number
```

How thickly fallen leaves lie on the terrain facing up, from 0 (none, the default) to 1 (a carpet), thickest under trees' crowns and none under roofs; snow covers them and rain darkens them. Shown whatever FollowsCalendar says.

#### LitterFreshness

```luau
Season.LitterFreshness: number
```

The share of the fallen leaves still in their autumn colours, from 0 (all brown, the default) to 1.

#### FallingLeaves

```luau
Season.FallingLeaves: number
```

How many leaves fall from trees' crowns round the camera now, from 0 (none, the default) to 1: they flutter and tumble down on the wind and settle on the ground under them, then fade into the litter.

