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

