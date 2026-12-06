---
description: "Inside Lighting: the climate."
---

# Climate

```luau
Instance.new("Climate")
```

Inside Lighting: the climate. During Play it runs a calendar through Spring, Summer, Autumn and Winter (its Biome's, or a ClimateSeason's for each season that has one), a temperature that rises by day, falls by night and moves with passing cold and warm fronts, and seeded storms whose rain, sleet or snow follows the temperature. It drives Lighting's Weather and Season (making them if there are none), Lighting's ClockTime (DrivesClock), the Clouds (DrivesClouds) and the World's GlobalWind (DrivesWind). The same Seed gives the same year every time; 0 picks a new one each Play. The first in Lighting is used; it does nothing outside Play.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
Climate.Enabled: boolean
```

Runs the climate during Play (true by default). When false, the Weather and Season stay as they are set.

#### Biome

```luau
Climate.Biome: EnumClimateBiome | "TemperateForest" | "Boreal" | "Alpine" | "Arid"
```

The preset seasons (`Enum.ClimateBiome`) for every season without a ClimateSeason of its own: TemperateForest (the default), Boreal, Alpine or Arid. Setting it changes the seasons that have no ClimateSeason; Climate:ApplyBiome also rewrites the ClimateSeasons.

#### Day

```luau
Climate.Day: number
```

Game days since the first spring began; the fraction is the time of day (0.25 is 06:00, the default, 0.5 noon). It moves on by itself during Play while ClockRunning is on. Set it to jump to another day.

#### DayLength

```luau
Climate.DayLength: number
```

How many real seconds a game day takes (1200, twenty minutes, by default).

#### ClockRunning

```luau
Climate.ClockRunning: boolean
```

Whether Day moves on by itself during Play (true by default). When false, the time stands still but the climate still drives the Weather and Season for that moment.

#### LengthUnit

```luau
Climate.LengthUnit: EnumClimateLengthUnit | "GameDays" | "RealMinutes"
```

How a ClimateSeason's Length reads (`Enum.ClimateLengthUnit`): GameDays (the default) or RealMinutes.

#### Seed

```luau
Climate.Seed: number
```

Every random draw (fronts, storms) starts from it, so the same Seed gives the same year every time. 0 (the default) picks a new seed each Play and writes it here, so a run can be replayed.

#### TransitionDays

```luau
Climate.TransitionDays: number
```

The game days over which one season eases into the next, half on each side of the change (3 by default).

#### FrontStrength

```luau
Climate.FrontStrength: number
```

How many degrees passing cold and warm fronts move the temperature, at most (4 by default).

#### FrontDays

```luau
Climate.FrontDays: number
```

How many game days a front lasts, roughly (3.5 by default).

#### RainSnowTemperature

```luau
Climate.RainSnowTemperature: number
```

The temperature in degrees Celsius below which snow falls instead of rain (0 by default).

#### SleetBand

```luau
Climate.SleetBand: number
```

Within this many degrees either side of RainSnowTemperature, sleet falls: rain with wet flakes (1 by default; 0 for none).

#### LapseRate

```luau
Climate.LapseRate: number
```

How many degrees colder it is per 100 studs up, for GetTemperatureAt (0.2 by default).

#### DrivesClock

```luau
Climate.DrivesClock: boolean
```

Whether it sets Lighting's ClockTime from the time of day in Day (true by default).

#### DrivesClouds

```luau
Climate.DrivesClouds: boolean
```

Whether it sets the Clouds' Cover and Density from the storms: overcast through a storm, clearing after (true by default). Needs Clouds in Lighting.

#### DrivesWind

```luau
Climate.DrivesWind: boolean
```

Whether it sets the World's GlobalWind: a breeze that wanders day by day, rising in storms (false by default).

#### Temperature

```luau
Climate.Temperature: number
```

Read-only: the temperature now in degrees Celsius, at height 0.

#### CurrentSeason

```luau
Climate.CurrentSeason: EnumSeason | "Spring" | "Summer" | "Autumn" | "Winter"
```

Read-only: the season now (`Enum.Season`).

#### SeasonProgress

```luau
Climate.SeasonProgress: number
```

Read-only: how far through the season it is, from 0 to 1.

#### Storming

```luau
Climate.Storming: boolean
```

Read-only: whether rain, sleet or snow is falling now.

### Functions

#### ApplyBiome

```luau
Climate:ApplyBiome(name: string): ()
```

Sets this Climate's Biome to a preset (see GetBiomeNames; case and spaces don't matter) and rewrites its ClimateSeasons with the preset's values, in its LengthUnit.

#### GetBiomeNames

```luau
Climate:GetBiomeNames(): { string }
```

The names ApplyBiome takes: TemperateForest, Boreal, Alpine and Arid.

#### GetTemperatureAt

```luau
Climate:GetTemperatureAt(position: Vector3?, day: number?): number
```

The air temperature in degrees Celsius at `position` (its height: LapseRate degrees colder per 100 studs up; nil for height 0) at game day `day` (nil for now), from the same seeded model the climate runs, storms and fronts included.

#### GetSeasonAt

```luau
Climate:GetSeasonAt(day: number?): (EnumItem, number)
```

The season at game day `day` (nil for now), and how far through it, from 0 to 1.

#### GetForecast

```luau
Climate:GetForecast(days: number?): { { Day: number, Season: EnumItem, Low: number, High: number, Precipitation: EnumItem, StormHours: number, Intensity: number } }
```

What the next `days` game days (7 if nil, up to 366) will bring, from today's start, worked out from the same Seed the climate runs, so it comes true: a table a day with Day, Season, Low and High (degrees Celsius), Precipitation (Enum.Precipitation: None, Rain, Sleet or Snow), StormHours and Intensity (the strongest storm's peak, 0 to 1).

