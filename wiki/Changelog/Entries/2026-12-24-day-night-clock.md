---
date: 2026-12-24
history: Climate day and night: the clock's pace, endless days and nights, seasonal daylight, the calendar outputs
pages: Architecture/Architecture-Decisions/ADR-0060-The-Climate-Drives-Weather-And-Season
by: Claude
---
- **Day and night on the Climate's clock** (`core` `climate/clock.rs`, `sun::sun_direction_on`): a full 24-hour day takes `DayLength` at an even pace, `DaytimeScale` and `NightScale` stretch the hours the sun is up or down, `EndlessDay` and `EndlessNight` hold the clock at noon or midnight, `DaysPerYear` stretches the biome's seasons. `SeasonalDaylight` (on) makes the sun follow the seasons from Lighting's latitude by writing Lighting's new `SunDeclination` (Simple sun, 0 by default: the old equinox day exactly) or `Date` (Geographic). `DrivesWeather` off runs the year without storms. New outputs `Year`, `DayOfYear`, `DayOfSeason`, `IsDaytime`, `SunriseTime`, `SunsetTime`, `DaylightHours`. **Decision:** solstices in the middle of summer and winter, so a whole summer has long days. `docs/rendering/climate.md#day-and-night`.
