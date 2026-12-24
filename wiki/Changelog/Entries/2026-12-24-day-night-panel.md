---
date: 2026-12-24
by: Claude
---
- **Day and Night section and the clock block** (`editor` `climate_inspector.rs`, `blocks-runtime` `WhenClock`): Lighting's one Day and night cycle switch adds a Climate (first day of spring at Lighting's `ClockTime`) or turns it off; a 24-hour dial (drag to preview a time), the date, today's sunrise and sunset and the real time a day, its daylight and its night take, shown in Play too; quick Day length (minutes), Days per year, Seasons bring weather and Latitude picks with the year's shortest and longest day. Properties shows `DayLength` in minutes (`ScrubRule::per`). The Events block *when the clock reaches* writes `Lighting.Climate.<signal>:Connect` or `Lighting.Climate:AtTime`, and reads back from Luau. `docs/rendering/climate.md#how`.
