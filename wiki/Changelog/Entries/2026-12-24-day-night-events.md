---
date: 2026-12-24
by: Claude
---
- **The Climate's clock events** (`script` `climate_events.rs` `ClockWatch`, `climate.rs`): `DayStarted(year, dayOfYear)`, `Sunrise`, `Sunset`, `SeasonChanged(season)`, `YearStarted(year)`, found at the start of each `heartbeat` from how the Climate's `Day` moved (a forward step of up to a day passes each time once; a longer jump fires only the new day, season or year), so a joined player's LocalScripts get them from the replicated properties. `climate:GetTimeSignal(hour)` / `AtTime(hour, fn)` (new `Event::ClockTime(minute)`), `GetDate`, `GetSunTimes`, `SetTime`. `docs/rendering/climate.md#scripts`.
