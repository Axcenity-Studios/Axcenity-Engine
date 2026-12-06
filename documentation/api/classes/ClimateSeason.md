---
description: "Inside a Climate: one season's own length, temperatures and storms, in place of the Climate's Biome's for that season."
---

# ClimateSeason

```luau
Instance.new("ClimateSeason")
```

Inside a Climate: one season's own length, temperatures and storms, in place of the Climate's Biome's for that season. Climate:ApplyBiome rewrites it with the biome's values.

It also has every member of [Instance](Instance.md).

### Properties

#### Season

```luau
ClimateSeason.Season: EnumSeason | "Spring" | "Summer" | "Autumn" | "Winter"
```

Which season it sets (`Enum.Season`): Spring (the default), Summer, Autumn or Winter. Of two for the same season, the later one is used.

#### Length

```luau
ClimateSeason.Length: number
```

How long the season lasts, in the Climate's LengthUnit (7 by default).

#### MinTemperature

```luau
ClimateSeason.MinTemperature: number
```

The season's mean daily low, degrees Celsius, reached around 06:00 (4 by default).

#### MaxTemperature

```luau
ClimateSeason.MaxTemperature: number
```

The season's mean daily high, degrees Celsius, reached around 15:00 (15 by default).

#### PrecipitationChance

```luau
ClimateSeason.PrecipitationChance: number
```

The chance a storm starts on a given day, from 0 to 1 (0.45 by default).

#### StormMinHours

```luau
ClimateSeason.StormMinHours: number
```

The shortest a storm lasts, in game hours (2 by default).

#### StormMaxHours

```luau
ClimateSeason.StormMaxHours: number
```

The longest a storm lasts, in game hours (10 by default).

#### DrySpellMinHours

```luau
ClimateSeason.DrySpellMinHours: number
```

After a storm, no other starts for at least this many game hours (8 by default).

#### DrySpellMaxHours

```luau
ClimateSeason.DrySpellMaxHours: number
```

A drought breaks after this many game hours without a storm (30 by default; 0 for no limit).

#### IntensityMin

```luau
ClimateSeason.IntensityMin: number
```

How hard the weakest storm gets at its peak, from 0 to 1 (0.3 by default).

#### IntensityMax

```luau
ClimateSeason.IntensityMax: number
```

How hard the strongest storm gets at its peak, from 0 to 1 (0.7 by default).

