# Climate

A `Climate` inside Lighting runs the year during Play: a calendar through Spring, Summer, Autumn and Winter, a temperature that rises by day, falls by night and moves with passing fronts, and seeded storms whose rain, sleet or snow follows the temperature. It draws nothing itself. It drives the objects that already draw: Lighting's `Weather` and `Season` (made if Lighting has none), `Lighting.ClockTime`, the `Clouds` and, if asked, the World's `GlobalWind`. Insert it from Insert ▸ Lighting ▸ Sky; the first in Lighting is used.

## Objects

**Climate** (in Lighting): `Enabled`, `Biome` (`Enum.ClimateBiome`: TemperateForest, Boreal, Alpine, Arid), `Day` (game days since the first spring; the fraction is the time of day), `DayLength` (real seconds a game day), `ClockRunning`, `LengthUnit` (`Enum.ClimateLengthUnit`: GameDays, RealMinutes), `Seed` (0 picks one each Play and writes it back), `TransitionDays`, `FrontStrength`, `FrontDays`, `RainSnowTemperature`, `SleetBand`, `LapseRate`, `DrivesClock`, `DrivesClouds`, `DrivesWind`, and the ground's: `MaxSnowDepth` (studs, up to 2), `SnowfallRate` (studs an hour of full snowfall), `StormVariance` (0 to 1), `MeltRate` (studs a degree-hour), `SunMelt`, `CanopyMelt` (0 to 1), `DryingRate` (share an hour). Read-only outputs: `Temperature` (°C), `CurrentSeason`, `SeasonProgress`, `Storming`, `SnowDepth` and `CanopySnowDepth` (studs).

**Weather** gains `OpenSnowShare` (1 by default) and `CanopySnowShare` (0.35): the share of `SnowThickness` lying in the open and under a whole canopy of crowns. Without a Climate they keep the look the crowns always gave (0.65 kept off).

**ClimateSeason** (in a Climate): one season's `Length`, `MinTemperature`, `MaxTemperature` (mean daily low and high), `PrecipitationChance` (per day), `StormMinHours`, `StormMaxHours`, `DrySpellMinHours`, `DrySpellMaxHours` (0: none) and `IntensityMin`, `IntensityMax`, in place of the biome's for its `Season`. The inspector's Customize Seasons adds all four filled from the biome; `Climate:ApplyBiome` rewrites them.

## How

`core/src/climate.rs` reads the config (`ClimateConfig::read`); `climate/model.rs` is the maths, every part a pure function of the config, the seed and the time:

- **Calendar.** `place(day)`: the season and how far through it; the year (the four lengths) wraps.
- **Temperature.** Each season's mean low and high, eased into its neighbours over `TransitionDays` around each boundary (`profile_at`). The day's curve (`diurnal`) has its low at 06:00 and its high at 15:00 (rising over nine hours, falling over fifteen). Fronts are seeded value noise over `FrontDays` (two octaves), up to `FrontStrength` degrees. A storm's cloud pulls the temperature 60% toward the day's mean at its peak. `temperature_at` takes `LapseRate` off per 100 studs up.
- **Storms.** Each whole day rolls its own storm by its season's chance (`storm_of_day`): a start within the day, a length and a peak from the season's ranges. A storm that would start inside the last one's dry spell waits for it, and is dropped if that takes it past its day; with none for `DrySpellMaxHours`, one comes then. The pass runs from `STORM_LOOKBACK` (21) days before the asked day, so a day's storm is the same however it is asked for. A storm builds over its first fifth and eases over its last quarter (`Storm::envelope`), with a little gusting.
- **Phase.** Above `RainSnowTemperature + SleetBand` it rains, within the band it sleets, below it snows. `Enum.Precipitation.Sleet` falls as rain (75% of the intensity) and wet flakes (45%) that wet what they land on and don't settle (`core::weather::SLEET_RAIN`, `SLEET_SNOW`).
- **Clouds.** Full through a storm, building over the six hours before and clearing over the six after (`cloudiness`): `Cover` 0.3 to 0.98, `Density` 0.5 to 0.95.

`sim`'s `climate` step (before `heartbeat`, every host; a device following a server skips it and takes the server's properties) calls `ClimateSim::step`: it moves `Day` on by the frame's seconds over `DayLength`, jumps when a script or the inspector moved `Day`, and writes the state. A value is written only when it changed by more than a small step (a game minute for `Day`, 0.05° for `Temperature`, 1% for shares), so the world isn't rewritten each frame; the Weather's `TransitionTime` is set to 2 seconds so the steps between writes ease. 

**The ground** (`climate/ground.rs`, stage 2) remembers what fell. Unlike the rest it builds up, so `Ground::stepped` steps it in fixed quarter-hour steps (`STEP_DAYS`), the same on every host whatever its frame rate, from bare and dry two years (at most 400 days) before (`replay_start`), so the first spring has last winter's snow; once a summer has melted and dried everything, a jump and a steady run give the same ground. `GroundRun` keeps where it got to (a frame takes at most one step, between steps it blends), and works it out again on a jump or a config change. `StormCache` works out each day's storm once.

- **Snow** lays `SnowfallRate × Intensity` studs an hour in the open, times a seeded factor per storm and per year (`StormVariance`: ±60% and ±50% at 1); sleet a seventh as much; under a whole canopy a third (`CANOPY_CATCH` 0.65 kept off). It packs down 0.3% an hour and stops at `MaxSnowDepth`.
- **Melt**: `MeltRate` studs per degree above freezing an hour; in the open the sun adds up to `SunMelt` times that at noon (sun from 06:00 to 18:00, a fifth through overcast); under crowns `CanopyMelt` of it and no sun, so the shade's snow outlasts the open's in spring. Rain melts snow as if 2 degrees warmer.
- **Wetness**: rain wets 1.5 an hour at full intensity, sleet 1, and each stud of meltwater 30; when nothing wet falls it dries by `DryingRate` an hour scaled by warmth (a quarter at 0°, up from there) and up to three times faster in full sun, 15% as fast frozen.

What the climate writes into the Weather: `Wetness` is the ground's; `SnowThickness` the deeper of the open's and the canopy's depth (at least 0.01, since 0 means the default); `SnowCover` rises to whole by 0.12 studs; `OpenSnowShare` and `CanopySnowShare` are each depth over that thickness. The scene eases the shares with the rest (`Weather::snow_shares`), the renderer puts them in `Frame::climate` (xy), and lighting.wgsl's `weather_open_shares` lies the snow between them by the field's canopy. Everything that reads the snow's depth through it (terrain lift, snow on items, prints, banks) follows. On the CPU, `core::weather::weather_under(world, target, point, canopy)` reads the same depth under a canopy (`weather_at` is the open's), for footsteps and movement.

The editor's Climate section (`editor/src/climate_inspector.rs`, shown for a selected Climate, ClimateSeason or Lighting) has the biome buttons, Customize Seasons, what the climate is doing on its Day, a week's forecast and Preview Day, which writes that day's Weather and Season into the edit world once (`climate::preview`), as an undoable edit.

## Scripts

`climate:ApplyBiome(name)`, `Climate.GetBiomeNames()`, `climate:GetTemperatureAt(position?, day?)`, `climate:GetSeasonAt(day?)` (an `Enum.Season` and progress) and `climate:GetForecast(days?)` (a table a day: Day, Season, Low, High, Precipitation, StormHours, Intensity) and `climate:GetGroundAt(day?)` (SnowDepth, CanopySnowDepth, Wetness) answer from the same model (`script/src/climate.rs`). Watch an output with `GetPropertyChangedSignal("CurrentSeason")` or `"Storming"`.

## Limits

- It runs during Play only; in the editor, Preview Day shows a chosen day.
- One temperature for the world at height 0; `LapseRate` is only for `GetTemperatureAt`.
- Sleet's pellets fall as snowflakes do (slowly); freezing rain leaves no ice.
- One snow depth for the open and one for a whole canopy, everywhere: no drifting by wind, no slope or aspect (a north face melts as fast as a south one), no ground heat. Depth stops at 2 studs (the Weather's `SnowThickness` limit).
- Wetness is one value for the world; puddles in hollows show it as before (`weather.md`).
- `GetGroundAt` works the ground out from two years back on each call (a few milliseconds): don't call it every frame.
