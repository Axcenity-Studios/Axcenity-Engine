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

How many real seconds a full 24-hour game day takes at an even pace (1200, twenty minutes, by default). Daytime and night each take their share of it (a summer day with 15 hours of sun spends 15/24 of it in daylight); DaytimeScale and NightScale stretch them.

#### ClockRunning

```luau
Climate.ClockRunning: boolean
```

Whether Day moves on by itself during Play (true by default). When false, the time stands still but the climate still drives the Weather and Season for that moment.

#### DaysPerYear

```luau
Climate.DaysPerYear: number
```

Game days in a year (28, four weeks, by default). The biome's seasons stretch to fit; a ClimateSeason's Length counts as it is.

#### DaytimeScale

```luau
Climate.DaytimeScale: number
```

How many times longer daytime lasts than at DayLength's even pace (1 by default): 2 makes daytime twice as long, 0.5 half as long. Only the hours the sun is up change pace.

#### NightScale

```luau
Climate.NightScale: number
```

How many times longer the night lasts than at DayLength's even pace (1 by default): 0.5 makes nights pass twice as fast.

#### EndlessDay

```luau
Climate.EndlessDay: boolean
```

If true, the clock runs on to noon and stops there, so the day never ends (false by default). The temperature, seasons and weather still follow Day.

#### EndlessNight

```luau
Climate.EndlessNight: boolean
```

If true, the clock runs on to midnight and stops there, so the night never ends (false by default).

#### SeasonalDaylight

```luau
Climate.SeasonalDaylight: boolean
```

If true (the default), the sun follows the seasons as on Earth, from Lighting's GeographicLatitude: short days with a low sun in winter, long days with a high one in summer. The Climate sets Lighting's SunDeclination (SunMode Simple) or Date (Geographic) as the year goes. Only while DrivesClock is on.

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

#### DrivesWeather

```luau
Climate.DrivesWeather: boolean
```

Whether its storms happen and it sets the Weather (true by default). When false, the climate runs day and night, the seasons, the temperature and the leaves only, and the Weather (and Clouds) stay as they are set.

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

#### MaxSnowDepth

```luau
Climate.MaxSnowDepth: number
```

The deepest snow lies, in studs, from 0 to 2 (1.5 by default). The Weather's SnowThickness follows the snow's depth up to it.

#### SnowfallRate

```luau
Climate.SnowfallRate: number
```

Studs of snow an hour of snowfall at full Intensity lays down in the open (0.1 by default). Sleet lays down a seventh as much; under a whole canopy of crowns a third gets through.

#### StormVariance

```luau
Climate.StormVariance: number
```

How much one storm's snowfall and one winter's differ from the usual, from 0 (all alike) to 1 (0.5 by default): some storms bury the ground, some dust it, and some winters are deep.

#### MeltRate

```luau
Climate.MeltRate: number
```

Studs of snow each degree above freezing melts an hour, out of the sun (0.004 by default). Rain on snow melts it faster; the meltwater wets the ground.

#### SunMelt

```luau
Climate.SunMelt: number
```

How much faster the noon sun melts snow in the open under a clear sky (1.5 by default: two and a half times as fast). Clouds take most of it away.

#### CanopyMelt

```luau
Climate.CanopyMelt: number
```

How fast snow under the crowns melts against the open's, out of the sun, from 0 to 1 (0.4 by default): the shade keeps it after the open's has gone.

#### DryingRate

```luau
Climate.DryingRate: number
```

The share of the ground's wetness that dries an hour at 9 degrees under cloud (0.08 by default); faster warm and in the sun, hardly at all below freezing, and not while it rains.

#### DrivesLeaves

```luau
Climate.DrivesLeaves: boolean
```

Whether it sets the Season's leaves from its leaf year (true by default): FollowsCalendar off, and LeafColor, LeafFall, Dryness, Freshness, LeafLitter, LitterFreshness and FallingLeaves from the weather.

#### LeafTurnTemperature

```luau
Climate.LeafTurnTemperature: number
```

Degrees Celsius below which deciduous leaves begin to turn, in the half of the year after midsummer (10 by default).

#### LeafTurnRate

```luau
Climate.LeafTurnRate: number
```

The share of their turn the leaves make a day 8 degrees below LeafTurnTemperature (0.25 by default; frost turns them faster). Days are a 28-day year's: in a longer year it takes as many more days.

#### LeafFallRate

```luau
Climate.LeafFallRate: number
```

The share of a tree's leaves that falls a day once they've turned (0.25 by default); storms and frost strip them faster. Days are a 28-day year's.

#### BudBurstWarmth

```luau
Climate.BudBurstWarmth: number
```

Degree-days above 5 degrees Celsius after midwinter before leaves come out (15 by default): a cold spring leafs late. Days are a 28-day year's.

#### LitterDecay

```luau
Climate.LitterDecay: number
```

The share of a full leaf litter that rots away a day (0.05 by default): faster warm and wet, slowly frozen. Days are a 28-day year's.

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

#### Year

```luau
Climate.Year: number
```

Read-only: the year, counted from 1 (Day 0 is the first day of spring in year 1).

#### DayOfYear

```luau
Climate.DayOfYear: number
```

Read-only: the day of the year, from 1 to DaysPerYear.

#### DayOfSeason

```luau
Climate.DayOfSeason: number
```

Read-only: the day of the season, from 1.

#### IsDaytime

```luau
Climate.IsDaytime: boolean
```

Read-only: whether the sun is up now.

#### SunriseTime

```luau
Climate.SunriseTime: number
```

Read-only: the clock hour the sun rises today (6 on an equinox day). With the midnight sun or in the polar night, DaylightHours is 24 or 0.

#### SunsetTime

```luau
Climate.SunsetTime: number
```

Read-only: the clock hour the sun sets today (18 on an equinox day).

#### DaylightHours

```luau
Climate.DaylightHours: number
```

Read-only: how many hours the sun is up today, from 0 to 24.

#### SnowDepth

```luau
Climate.SnowDepth: number
```

Read-only: how deep the snow lies now in the open, in studs.

#### CanopySnowDepth

```luau
Climate.CanopySnowDepth: number
```

Read-only: how deep the snow lies now under a whole canopy of crowns, in studs.

#### LeafColor

```luau
Climate.LeafColor: number
```

Read-only: how far deciduous leaves have turned now, from 0 to 1.

#### LeafFall

```luau
Climate.LeafFall: number
```

Read-only: the share of deciduous leaves fallen now, from 0 to 1.

#### LeafLitter

```luau
Climate.LeafLitter: number
```

Read-only: how thickly fallen leaves lie on the ground now, from 0 to 1.

### Events

#### DayStarted

```luau
Climate.DayStarted: Signal
```

Fires at midnight, as a new day starts. The handler gets the Year and the DayOfYear (both from 1).

#### Sunrise

```luau
Climate.Sunrise: Signal
```

Fires when the clock passes today's sunrise (SunriseTime). Not under the midnight sun or in the polar night, and not when a script jumps Day more than a day.

#### Sunset

```luau
Climate.Sunset: Signal
```

Fires when the clock passes today's sunset (SunsetTime).

```lua
local climate = game.Lighting.Climate
climate.Sunset:Connect(function()
	world.StreetLamp.PointLight.Enabled = true
end)
climate.Sunrise:Connect(function()
	world.StreetLamp.PointLight.Enabled = false
end)
```

#### SeasonChanged

```luau
Climate.SeasonChanged: Signal
```

Fires when a new season starts, or a script moves Day into another one. The handler gets the new season (`Enum.Season`).

```lua
local climate = game.Lighting.Climate
climate.SeasonChanged:Connect(function(season)
	if season == Enum.Season.Winter then
		world.Pond.Material = Enum.Material.Ice
	end
end)
```

#### YearStarted

```luau
Climate.YearStarted: Signal
```

Fires when a new year starts (the first day of spring). The handler gets the new Year.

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

#### GetGroundAt

```luau
Climate:GetGroundAt(day: number?): { SnowDepth: number, CanopySnowDepth: number, Wetness: number, LeafColor: number, LeafFall: number, LeafLitter: number }
```

What lies on the ground at game day `day` (nil for now), worked out from the same Seed the climate runs: SnowDepth (studs in the open), CanopySnowDepth (studs under a whole canopy of crowns, which gets less snow but keeps it longer), Wetness (0 to 1: rain and meltwater wet the ground; it dries when nothing falls, faster warm and sunny), and the leaves' year: LeafColor (how far deciduous leaves have turned), LeafFall (the share fallen) and LeafLitter (how thickly fallen leaves lie), each 0 to 1.

#### GetDate

```luau
Climate:GetDate(day: number?): { Year: number, Season: EnumItem, DayOfSeason: number, DayOfYear: number, Hour: number, Minute: number, ClockTime: number, Text: string }
```

The calendar date and clock at game day `day` (nil for now): Year, Season (Enum.Season), DayOfSeason and DayOfYear (each from 1), Hour and Minute (whole numbers), ClockTime (hours, with the fraction) and Text, such as "Spring 3, Year 1, 06:30", ready to show players.

```lua
local climate = game.Lighting.Climate
local date = climate:GetDate()
print(date.Text) -- Summer 3, Year 1, 18:30
if date.Season == Enum.Season.Summer and date.Hour >= 18 then
	print("A long summer evening")
end
```

#### GetSunTimes

```luau
Climate:GetSunTimes(day: number?): (number, number, number)
```

When the sun rises and sets at game day `day` (nil for today), as clock hours, and how many hours it's up. With SeasonalDaylight, summer days are longer and winter days shorter, by Lighting's GeographicLatitude.

#### SetTime

```luau
Climate:SetTime(hour: number): ()
```

Moves the clock to `hour` (0 to 24, such as 18.5 for half past six in the evening) on the same day, by setting Day. To change the day too, set Day: whole days since the first spring, plus the hour as a fraction.

#### GetTimeSignal

```luau
Climate:GetTimeSignal(hour: number): Signal
```

A signal that fires each day when the clock passes `hour` (0 to 24, to the minute), with the hour. Not when a script jumps Day more than a day, and not while the clock stands still.

#### AtTime

```luau
Climate:AtTime(hour: number, handler: (hour: number) -> ()): Connection
```

Calls `handler` each day when the clock passes `hour` (0 to 24, such as 18 for six in the evening), with the hour, and returns the connection: call its Disconnect to stop. The same as GetTimeSignal(hour):Connect(handler).

```lua
local climate = game.Lighting.Climate
climate:AtTime(18, function()
	print("Six o'clock: the shop closes")
	world.ShopDoor.Transparency = 0
end)
```

