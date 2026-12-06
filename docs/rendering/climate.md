# Climate

A `Climate` inside Lighting runs the year during Play: a calendar through Spring, Summer, Autumn and Winter, a temperature that rises by day, falls by night and moves with passing fronts, and seeded storms whose rain, sleet or snow follows the temperature. It draws nothing itself. It drives the objects that already draw: Lighting's `Weather` and `Season` (made if Lighting has none), `Lighting.ClockTime`, the `Clouds` and, if asked, the World's `GlobalWind`. Insert it from Insert ▸ Lighting ▸ Sky; the first in Lighting is used.

## Objects

**Climate** (in Lighting): `Enabled`, `Biome` (`Enum.ClimateBiome`: TemperateForest, Boreal, Alpine, Arid), `Day` (game days since the first spring; the fraction is the time of day), `DayLength` (real seconds a game day), `ClockRunning`, `LengthUnit` (`Enum.ClimateLengthUnit`: GameDays, RealMinutes), `Seed` (0 picks one each Play and writes it back), `TransitionDays`, `FrontStrength`, `FrontDays`, `RainSnowTemperature`, `SleetBand`, `LapseRate`, `DrivesClock`, `DrivesClouds`, `DrivesWind`. Read-only outputs: `Temperature` (°C), `CurrentSeason`, `SeasonProgress`, `Storming`.

**ClimateSeason** (in a Climate): one season's `Length`, `MinTemperature`, `MaxTemperature` (mean daily low and high), `PrecipitationChance` (per day), `StormMinHours`, `StormMaxHours`, `DrySpellMinHours`, `DrySpellMaxHours` (0: none) and `IntensityMin`, `IntensityMax`, in place of the biome's for its `Season`. The inspector's Customize Seasons adds all four filled from the biome; `Climate:ApplyBiome` rewrites them.

## How

`core/src/climate.rs` reads the config (`ClimateConfig::read`); `climate/model.rs` is the maths, every part a pure function of the config, the seed and the time:

- **Calendar.** `place(day)`: the season and how far through it; the year (the four lengths) wraps.
- **Temperature.** Each season's mean low and high, eased into its neighbours over `TransitionDays` around each boundary (`profile_at`). The day's curve (`diurnal`) has its low at 06:00 and its high at 15:00 (rising over nine hours, falling over fifteen). Fronts are seeded value noise over `FrontDays` (two octaves), up to `FrontStrength` degrees. A storm's cloud pulls the temperature 60% toward the day's mean at its peak. `temperature_at` takes `LapseRate` off per 100 studs up.
- **Storms.** Each whole day rolls its own storm by its season's chance (`storm_of_day`): a start within the day, a length and a peak from the season's ranges. A storm that would start inside the last one's dry spell waits for it, and is dropped if that takes it past its day; with none for `DrySpellMaxHours`, one comes then. The pass runs from `STORM_LOOKBACK` (21) days before the asked day, so a day's storm is the same however it is asked for. A storm builds over its first fifth and eases over its last quarter (`Storm::envelope`), with a little gusting.
- **Phase.** Above `RainSnowTemperature + SleetBand` it rains, within the band it sleets, below it snows. `Enum.Precipitation.Sleet` falls as rain (75% of the intensity) and wet flakes (45%) that wet what they land on and don't settle (`core::weather::SLEET_RAIN`, `SLEET_SNOW`).
- **Clouds.** Full through a storm, building over the six hours before and clearing over the six after (`cloudiness`): `Cover` 0.3 to 0.98, `Density` 0.5 to 0.95.

`sim`'s `climate` step (before `heartbeat`, every host; a device following a server skips it and takes the server's properties) calls `ClimateSim::step`: it moves `Day` on by the frame's seconds over `DayLength`, jumps when a script or the inspector moved `Day`, and writes the state. A value is written only when it changed by more than a small step (a game minute for `Day`, 0.05° for `Temperature`, 1% for shares), so the world isn't rewritten each frame; the Weather's `TransitionTime` is set to 2 seconds so the steps between writes ease. During stage 1 `Wetness` and `SnowCover` follow what falls; the ground's memory of rain and snow (depth, melt, drying) is stage 2.

The editor's Climate section (`editor/src/climate_inspector.rs`, shown for a selected Climate, ClimateSeason or Lighting) has the biome buttons, Customize Seasons, what the climate is doing on its Day, a week's forecast and Preview Day, which writes that day's Weather and Season into the edit world once (`climate::preview`), as an undoable edit.

## Scripts

`climate:ApplyBiome(name)`, `Climate.GetBiomeNames()`, `climate:GetTemperatureAt(position?, day?)`, `climate:GetSeasonAt(day?)` (an `Enum.Season` and progress) and `climate:GetForecast(days?)` (a table a day: Day, Season, Low, High, Precipitation, StormHours, Intensity) answer from the same model (`script/src/climate.rs`). Watch an output with `GetPropertyChangedSignal("CurrentSeason")` or `"Storming"`.

## Limits

- It runs during Play only; in the editor, Preview Day shows a chosen day.
- One temperature for the world at height 0; `LapseRate` is only for `GetTemperatureAt`.
- Sleet's pellets fall as snowflakes do (slowly); freezing rain leaves no ice.
